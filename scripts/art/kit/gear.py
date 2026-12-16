"""The kit's gear: every item's model, as voxels, one voxel per pixel of the drawn item (an item
`size` world pixels long is 2 x size voxels long). The held gear (weapons, shields, tools, lights,
backpacks, a book) and, by family, everything else that can lie on the ground: potions and
bottles, scrolls and books, food, coins, gems and jewellery, keys, wands and rods, bags, rope,
lights, adventuring gear, armour and clothing folded, ammunition, instruments, tool kits,
herbs and materials (`items.py` says which item uses which model).

Every item stands along +Y with its handle at the bottom, is thin along Z, and its front (a
blade's edge, an axe's head, a bow's back, a shield's face) is where `front` says. A thing that
stands (a potion, an apple, a pot) is built upright, +Y up, its front +Z; a flat one (a coin, a
ring, a sheet of paper) in the XY plane, its face +Z. That is also how it lies on the ground: the
engine lays long things along the ground, flat things on their face and stands the rest up
(`lying_rotation` in the engine's `model.rs`). Each builder returns the voxels and how the item
is held: the hold point, the direction from it to the far end, and the front (see `ItemModel` in
the engine)."""
import math

import numpy as np

from figure import CLOAK, CLOTH, LEATHER, LEATHER_DARK, MAIL, MAIL_DARK, METAL, METAL_DARK, RAG, STRAW, TRIM, rnd, shade
from kitlib import X, Y, Z, StaticMesh, Vox

WOOD, WOOD_DARK, STRING, FLAME, GLOW, MAGIC = "#8a5a2c", "#5e3c1e", "#d8d0c0", "#f2903c", "#f6d860", "#6a4a7a"


def grid():
    return Vox(np.zeros(3), X, Y, Z, 1.0, None)


def rod(v, y0, y1, color, w=2):
    """A shaft along Y, `w` voxels square, centred."""
    v.box((-(w // 2), w - w // 2), (y0, y1), (-(w // 2), w - w // 2), color)


def sword(length, blade=4, guard=METAL_DARK, pommel=METAL_DARK, fuller=None):
    v = grid()
    v.box((-1, 2), (0, 3), (-1, 1), pommel)
    rod(v, 3, 10, LEATHER_DARK)
    v.box((-5, 5), (10, 12), (-1, 1), guard)
    for y in range(12, length):
        left = length - y                                   # the tip narrows
        half = min(blade, left + 1) / 2
        for x in range(-rnd(half), rnd(half + .01)):
            v.set(x, y, -1 if blade < 5 else 0, fuller if fuller and x in (-1, 0) and left > 6 else METAL)
            if blade >= 5:
                v.set(x, y, -1, fuller if fuller and x in (-1, 0) and left > 6 else METAL)
    return v, (0, 6, 0), (0, 1, 0), (1, 0, 0)


def spear(length, grip=44.5):
    """A spear: held near the middle of the shaft (`grip` voxels from the butt, 2026-12-09: upright at rest
    with the fist at the hip, its butt on the ground)."""
    v = grid()
    rod(v, 0, length - 12, WOOD)
    rod(v, length - 14, length - 12, METAL_DARK, 4)
    for y in range(length - 12, length):
        t = (y - (length - 12)) / 12
        half = 3.2 * math.sin(math.pi * min(1, t * 1.15 + .12))
        for x in range(-rnd(half), rnd(half + .01)):
            v.set(x, y, -1, METAL)
            v.set(x, y, 0, METAL)
    return v, (0, grip, 0), (0, 1, 0), (1, 0, 0)


def staff(length):
    v = grid()
    rod(v, 0, length, WOOD)
    for y0 in (0, length - 6):
        rod(v, y0, y0 + 6, WOOD_DARK, 4 if y0 else 2)
    rod(v, length // 2 - 5, length // 2 + 5, LEATHER_DARK)
    return v, (0, length // 2, 0), (0, 1, 0), (0, 0, 1)


def axe(length):
    v = grid()
    rod(v, 0, length, WOOD)
    rod(v, 4, 12, LEATHER_DARK)
    top = length - 3
    for x in range(1, 10):                                   # the blade: wider toward its edge
        half = 2 + x * .75
        for y in range(rnd(top - 6 - half), rnd(top - 6 + half)):
            v.set(x, y, -1, METAL if x < 8 else "#d5dce6")
            v.set(x, y, 0, METAL if x < 8 else "#d5dce6")
    v.box((-3, 1), (top - 9, top - 3), (-1, 1), METAL_DARK)
    return v, (0, 8, 0), (0, 1, 0), (1, 0, 0)


def hammer(length, half=6, h=8, grip=8, top=1):
    """A hammer: its head `2 * half + 1` voxels across, `h` tall, its faces bright. The smith's
    (`hammer`, 0.41) is a hand hammer: a short handle and a small head (`clips.SMITH_HAMMER` is
    measured on it: the smith's blow lands its face on the anvil)."""
    v = grid()
    rod(v, 0, length, WOOD)
    v.box((-half, half + 1), (length - h - top, length - top), (-3, 3), METAL_DARK)
    for x in (-half, half):
        v.box((x, x + 1), (length - h - top, length - top), (-3, 3), METAL)
    return v, (0, grip, 0), (0, 1, 0), (1, 0, 0)


def pickaxe(length):
    v = grid()
    rod(v, 0, length, WOOD)
    for x in range(-14, 15):                                 # a curved head, its points down
        y = length - 4 - rnd((abs(x) / 14) ** 2 * 7)
        thick = 3 if abs(x) < 9 else 2 if abs(x) < 13 else 1
        v.box((x, x + 1), (y - thick, y), (-1, 1), METAL)
    v.box((-2, 3), (length - 8, length - 3), (-2, 2), METAL_DARK)
    return v, (0, 10, 0), (0, 1, 0), (1, 0, 0)


def hoe(length):
    v = grid()
    rod(v, 0, length, WOOD)
    v.box((1, 4), (length - 3, length), (-1, 1), METAL_DARK)
    v.box((4, 10), (length - 8, length), (-3, 3), METAL)
    v.box((4, 10), (length - 8, length - 2), (-2, 2), METAL)
    for k in (-3, 2):
        v.box((4, 10), (length - 2, length), (k, k + 1), METAL_DARK)
    return v, (0, rnd(length * .28), 0), (0, 1, 0), (1, 0, 0)


def broom(length):
    v = grid()
    rod(v, 0, length - 18, WOOD)
    rod(v, length - 20, length - 16, RAG, 4)
    for y in range(length - 16, length):
        half = 3 + (y - (length - 16)) * .28
        for x in range(-rnd(half), rnd(half)):
            for z in range(-2, 2):
                v.set(x, y, z, STRAW if (x + y) % 5 else "#b8943f")
    return v, (0, rnd(length * .25), 0), (0, 1, 0), (1, 0, 0)


def fishing_rod(length):
    v = grid()
    rod(v, 0, 10, LEATHER_DARK, 3)
    rod(v, 10, rnd(length * .6), WOOD)
    rod(v, rnd(length * .6), length, WOOD_DARK, 1)
    v.box((1, 4), (11, 15), (-1, 1), METAL_DARK)             # the reel
    v.set(1, length - 1, 0, STRING)
    return v, (0, 5, 0), (0, 1, 0), (1, 0, 0)


def torch(length):
    v = grid()
    rod(v, 0, length - 12, WOOD)
    rod(v, length - 18, length - 10, RAG, 4)
    for y in range(length - 10, length):                     # the flame
        t = (y - (length - 10)) / 10
        half = 2.6 * (1 - t) + .6
        for x in range(-rnd(half), rnd(half)):
            for z in range(-rnd(half), rnd(half)):
                v.set(x, y, z, GLOW if abs(x) + abs(z) < half * .8 and t > .15 else FLAME)
    return v, (0, 10, 0), (0, 1, 0), (1, 0, 0)


def lantern(length):
    v = grid()
    h = length - 8
    v.box((-4, 4), (0, 2), (-4, 4), METAL_DARK)
    v.box((-3, 3), (2, h - 2), (-3, 3), GLOW)
    for x, z in ((-4, -4), (3, -4), (-4, 3), (3, 3)):
        v.box((x, x + 1), (2, h - 2), (z, z + 1), METAL_DARK)
    v.box((-4, 4), (h - 2, h), (-4, 4), METAL_DARK)
    v.box((-2, 2), (h, h + 2), (-2, 2), METAL_DARK)
    for y in range(h + 2, length):                           # the ring it hangs by
        for x in (-2, 1) if y < length - 1 else range(-2, 2):
            v.set(x, y, 0, METAL)
    return v, (0, length - 1, 0), (0, -1, 0), (0, 0, 1)


def bow(length, bulge=9, wood=WOOD):
    """Its back bulges toward +X, the string runs straight between the tips."""
    v = grid()
    mid = length // 2
    for y in range(length):
        x = rnd(bulge * math.sin(math.pi * y / (length - 1)))
        thick = 2 if 4 < y < length - 5 else 1
        for d in range(thick):
            v.set(x - d, y, -1, wood)
            v.set(x - d, y, 0, wood)
        if 0 < y < length - 1:
            v.set(0, y, 0, STRING)
    for y in range(mid - 4, mid + 4):
        v.set(bulge, y, -1, LEATHER_DARK)
        v.set(bulge, y, 0, LEATHER_DARK)
        v.set(bulge - 1, y, -1, LEATHER_DARK)
        v.set(bulge - 1, y, 0, LEATHER_DARK)
    return v, (bulge - 1, mid, 0), (0, 1, 0), (1, 0, 0)


def crossbow(length, grip=18):
    """A crossbow: held at the middle of the stock, `grip` voxels from the butt (2026-12-09: the light one 18,
    the heavy one 22), the butt behind the fist and the prod ahead of it."""
    v = grid()
    v.box((-1, 2), (0, length - 4), (-1, 2), WOOD)
    v.box((-2, 3), (0, 8), (-1, 2), WOOD_DARK)               # the butt
    for x in range(-15, 16):                                 # the prod, bent back toward the butt
        y = length - 6 - rnd((abs(x) / 15) ** 2 * 6)
        v.box((x, x + 1), (y, y + 2), (0, 2), METAL_DARK)
    for x in range(-14, 15):
        v.set(x, length - 14, 1, STRING)
    v.box((0, 1), (length - 14, length - 2), (1, 2), METAL)   # the bolt
    return v, (0, grip, 0), (0, 1, 0), (1, 0, 0)


def shield(size):
    """A round wooden shield: its face toward +Z, the strap side at the back."""
    v = grid()
    r = size / 2
    for x in range(-rnd(r), rnd(r)):
        for y in range(-rnd(r), rnd(r)):
            d = math.hypot(x + .5, y + .5)
            if d > r:
                continue
            rim = d > r - 2
            plank = WOOD_DARK if (x + 100) % 6 == 0 else WOOD
            v.box((x, x + 1), (y, y + 1), (0, 2), METAL_DARK if rim else plank)
            if d < 3.5:
                v.set(x, y, 2, METAL)
                if d < 2:
                    v.set(x, y, 3, METAL)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def backpack(height, width, depth, color=LEATHER, flap=LEATHER_DARK, roll=None, trim=None):
    """Its flat side (toward the wearer's back) at -Z."""
    v = grid()
    h = height - (5 if roll else 0)
    for x in range(-width // 2, width // 2):
        for y in range(h):
            for z in range(depth):
                ex, ey, ez = min(x + width // 2, width // 2 - 1 - x), min(y, h - 1 - y), depth - 1 - z
                if ex + ey < 1 or (ex + ez < 1) or (ey + ez < 1 and y > h // 2):
                    continue
                front = z == depth - 1
                v.set(x, y, z, flap if y >= h * .62 else (trim if trim and front and ex == 2 else color))
    v.box((-1, 1), (rnd(h * .5), rnd(h * .62)), (depth, depth + 1), trim or METAL)      # the buckle
    v.box((-width // 4, width // 4), (2, rnd(h * .4)), (depth, depth + 1), flap)       # a front pocket
    if roll:
        for x in range(-width // 2 - 1, width // 2 + 1):
            for y in range(h, h + 5):
                for z in range(1, 6):
                    if min(y - h, h + 4 - y) + min(z - 1, 5 - z) >= 1:
                        v.set(x, y, z, roll if abs(x) not in (width // 2 - 2,) else LEATHER_DARK)
    return v, (0, rnd(h * .68), 0), (0, 1, 0), (0, 0, 1)


def book(height, width=10, cover="#6e2a22", pages="#eadfc4"):
    """A closed book carried at the side, hanging from the hand by its top edge (the item's
    hold style *Hang*): the spine along +Y at x = 0, the pages toward +X, the front cover with
    its emblem at +Z, turned away from the body."""
    v = grid()
    v.box((0, width), (0, height), (-2, -1), cover)                # the back cover
    v.box((0, width), (0, height), (1, 2), cover)                  # the front cover
    v.box((0, 1), (0, height), (-1, 1), cover)                     # the spine
    v.box((1, width - 1), (1, height - 1), (-1, 1), pages)         # the pages, inside the covers
    for y in (2, height - 3):                                      # gilt bands on the spine
        v.box((0, 1), (y, y + 1), (-2, 2), TRIM)
    v.box((width // 2 - 2, width // 2 + 1), (height // 2 - 2, height // 2 + 2), (2, 3), TRIM)   # the front's emblem
    return v, (width // 2, height, 0), (0, -1, 0), (0, 0, 1)


def open_book(height=14, half=9, tilt=25, cover="#6e2a22", pages="#eadfc4", ink="#6a5c50", ribbon="#a8322c"):
    """An open book held up to read (the activity *Read*, with the kit's `Read` clip): the two
    halves spread along X (the reader's right at +X), the spine along +Y from the near edge to
    the far one, the pages facing +Z with lines of text, a ribbon down the gutter. Held *Hang*
    on the right hand under the right half; the direction and front tip it `tilt` degrees up
    from level, its far edge away from the reader, so the pages face the reader's eyes whatever
    the arm does."""
    v = grid()
    v.box((-half - 1, half + 1), (0, height), (-2, -1), cover)              # the covers, spread
    v.box((-1, 1), (0, height), (-3, -2), cover)                            # the spine behind them
    for side in (-1, 1):
        x0, x1 = (1, half) if side > 0 else (-half, -1)
        v.box((x0, x1), (1, height - 1), (-1, 1), pages)                    # each half's pages, above the gutter
        for k, y in enumerate(range(3, height - 2, 2)):                    # lines of text
            short = 2 if (k + (side > 0)) % 3 == 2 else 0
            xs = range(x0 + 1, x1 - 2 - short) if side > 0 else range(x0 + 2 + short, x1 - 1)
            for x in xs:
                v.set(x, y, 0, ink)
    v.box((-1, 1), (1, height - 1), (-1, 0), pages)                         # the gutter
    v.box((0, 1), (-2, height - 1), (-1, 0), ribbon)                        # the ribbon, hanging out below
    s, c = round(math.sin(math.radians(tilt)), 4), round(math.cos(math.radians(tilt)), 4)
    return v, (rnd(half * .45), rnd(height * .3), -4), (0, -s, -c), (0, c, -s)


# file (under models/, without .glb): its builder. Lengths are 2 x the item's size in world pixels.
GEAR = {
    "sword": lambda: sword(48, 4),
    "iron_sword": lambda: sword(52, 4, fuller="#8d97a6"),
    "fine_iron_sword": lambda: sword(56, 5, guard=TRIM, pommel=TRIM, fuller="#d5dce6"),
    "spear": lambda: spear(96),
    "quarterstaff": lambda: staff(92),
    "axe": lambda: axe(52),
    "hammer": lambda: hammer(24, half=4, h=7, grip=6, top=0),
    "pickaxe": lambda: pickaxe(48),
    "hoe": lambda: hoe(72),
    "broom": lambda: broom(72),
    "fishing_rod": lambda: fishing_rod(88),
    "torch": lambda: torch(48),
    "lantern": lambda: lantern(24),
    "bow": lambda: bow(60),
    "crude_bow": lambda: bow(56, 7, WOOD_DARK),
    "crossbow": lambda: crossbow(48),
    "wooden_shield": lambda: shield(36),
    "backpack_small": lambda: backpack(22, 14, 7),
    "backpack_big": lambda: backpack(30, 18, 9, roll=CLOTH),
    "backpack_magic": lambda: backpack(24, 14, 7, MAGIC, "#4a3258", trim=TRIM),
    "book": lambda: book(16),
    "open_book": lambda: open_book(),
}


# ---------------------------------------------------------------------------------------------
# Families: everything else that lies on the ground. Shapes from a few primitives, parameters
# for colours and proportions; `FAMILY_GEAR` below names every model file.

GLASS, GLASS_DARK, CORK, PAPER, PARCHMENT, INK = "#cfe3ea", "#8fa8b0", "#a07850", "#eee8da", "#e2cc98", "#2a2230"
GOLD, SILVER, COPPER, BRONZE, IRON, BRASS = "#e0b848", "#c8ccd4", "#c47a48", "#b0803c", "#7c8490", "#d0a850"
WAX_RED, CLAY, STONE, STONE_DARK, BONE = "#b0302a", "#b86a44", "#9a968c", "#6e6a62", "#e8e0c8"
GREEN_LEAF, GREEN_DARK, CRUST, CRUST_DARK, DOUGH = "#5a9a3c", "#3c6a2a", "#c88a44", "#9a5e2a", "#e8c890"


def paint(color, x, y, z):
    return color(x, y, z) if callable(color) else color


def ball(v, c, r, color, ry=None, rz=None, keep=None):
    """An ellipsoid of voxels around `c` (voxel corners on whole numbers), radii r, ry, rz."""
    rx, ry, rz = r, ry or r, rz or r
    cx, cy, cz = c
    for x in range(math.floor(cx - rx), math.ceil(cx + rx) + 1):
        for y in range(math.floor(cy - ry), math.ceil(cy + ry) + 1):
            for z in range(math.floor(cz - rz), math.ceil(cz + rz) + 1):
                if ((x + .5 - cx) / rx) ** 2 + ((y + .5 - cy) / ry) ** 2 + ((z + .5 - cz) / rz) ** 2 <= 1 and (keep is None or keep(x, y, z)):
                    v.set(x, y, z, paint(color, x, y, z))


def tube(v, r, y0, y1, color, cx=0.0, cz=0.0, inner=0.0):
    """A cylinder along Y of radius `r` (a pipe when `inner`) from y0 to y1, centred on (cx, cz)."""
    for y in range(y0, y1):
        rr = r(y) if callable(r) else r
        for x in range(math.floor(cx - rr), math.ceil(cx + rr) + 1):
            for z in range(math.floor(cz - rr), math.ceil(cz + rr) + 1):
                d = math.hypot(x + .5 - cx, z + .5 - cz)
                if d <= rr and d >= inner:
                    v.set(x, y, z, paint(color, x, y, z))


def disc(v, r, z0, z1, color, cx=0.0, cy=0.0, inner=0.0):
    """A disc (a ring when `inner`) in the XY plane, from z0 to z1 thick, centred on (cx, cy)."""
    for x in range(math.floor(cx - r), math.ceil(cx + r) + 1):
        for y in range(math.floor(cy - r), math.ceil(cy + r) + 1):
            d = math.hypot(x + .5 - cx, y + .5 - cy)
            if inner <= d <= r:
                for z in range(z0, z1):
                    v.set(x, y, z, paint(color, x, y, z))


def standing(v, height, front=(0, 0, 1)):
    """How a thing that stands is held: at its middle, upright, its front +Z."""
    return v, (0, height // 2, 0), (0, 1, 0), front


def flat(v, length):
    """How a flat thing (in the XY plane, its face +Z) is held: at its bottom edge, along +Y."""
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def long(v, grip, front=(1, 0, 0)):
    return v, (0, grip, 0), (0, 1, 0), front


# Potions, vials, bottles, flasks -------------------------------------------------------------

def flask(liquid, shape="round", glass=GLASS, stopper=CORK, fill=.62, mark=None):
    """A glass vessel with `liquid` in it, standing: round (a potion), tall (a vial), square (an
    ink or oil bottle), cone (a poison), flat (a hip flask), bulb (an elixir, a long neck)."""
    v = grid()
    if shape == "round":
        body, neck = 9, (2, 3)
        ball(v, (0, 4.5, 0), 4.5, lambda x, y, z: liquid if y < 9 * fill else glass)
    elif shape == "tall":
        body, neck = 10, (2, 1)
        tube(v, 2.5, 0, 10, lambda x, y, z: liquid if y < 10 * fill else glass)
    elif shape == "square":
        body, neck = 8, (2, 2)
        for x in range(-3, 3):
            for y in range(0, 8):
                for z in range(-3, 3):
                    v.set(x, y, z, liquid if y < 8 * fill else glass)
    elif shape == "cone":
        body, neck = 9, (1, 2)
        tube(v, lambda y: 4.2 - y * .32, 0, 9, lambda x, y, z: liquid if y < 9 * fill else glass)
    elif shape == "flat":
        body, neck = 10, (2, 2)
        for x in range(-4, 4):
            for y in range(0, 10):
                for z in range(-2, 2):
                    if not ((x in (-4, 3)) and (y in (0, 9))):
                        v.set(x, y, z, liquid if y < 10 * fill else glass)
    else:  # bulb
        body, neck = 7, (2, 6)
        ball(v, (0, 3.5, 0), 3.5, lambda x, y, z: liquid if y < 7 * fill else glass, ry=3.5)
    w, h = neck
    top = body + h
    rod(v, body, top, glass, w)
    rod(v, top, top + 2, stopper, w + (1 if w == 2 else 2))
    v.set(1, body - 2 if shape != "bulb" else 5, 0 if shape in ("tall", "cone") else 3, "#ffffff")       # a glint
    if mark:
        for x in range(-1, 1):
            v.set(x, body // 2, 3 if shape in ("round", "square") else (2 if shape == "flat" else 3), mark)
    return standing(v, top)


def jug(body, glaze=None, liquid=None, handle=True, height=12, width=4.5):
    """A clay jug or pitcher with a handle and a spout."""
    v = grid()
    tube(v, lambda y: width - abs(y - height * .45) * .18, 0, height, lambda x, y, z: glaze if glaze and y in (height // 2, height // 2 + 1) else body)
    tube(v, 2.6, height, height + 2, body)
    if liquid:
        tube(v, 2, height + 1, height + 2, liquid)
    v.set(0, height + 1, 3, body)                                 # the spout
    if handle:
        for y in range(3, height - 1):
            v.set(0, y, -rnd(width) - 2 if 3 < y < height - 2 else -rnd(width) - 1, body)
        v.set(0, height - 2, -rnd(width) - 1, body)
        v.set(0, 3, -rnd(width) - 1, body)
    return standing(v, height + 2)


def tankard(body=METAL, band=METAL_DARK, lid=True, foam=None):
    v = grid()
    tube(v, 3.5, 0, 9, lambda x, y, z: band if y in (1, 7) else body)
    if foam:
        tube(v, 3.2, 9, 10, foam)
        ball(v, (0, 10, 0), 2.5, foam, ry=1.2)
    elif lid:
        tube(v, 3.8, 9, 10, band)
    for y in range(2, 8):
        v.set(-5, y, 0, band)
    v.set(-4, 2, 0, band)
    v.set(-4, 7, 0, band)
    return standing(v, 10)


def waterskin(leather=LEATHER, full=True):
    """A leather bag with a neck and a stopper, flat on its side (thin along Z)."""
    v = grid()
    t = 3 if full else 1.6
    ball(v, (0, 6, 0), 5, leather, ry=6, rz=t)
    rod(v, 11, 14, LEATHER_DARK, 2)
    rod(v, 14, 15, CORK, 2)
    for x in range(-4, 5):                                        # the strap
        if abs(x) > 1:
            v.set(x, 13 + (abs(x) // 3), 0, LEATHER_DARK)
    return long(v, 7, (0, 0, 1))


# Scrolls, papers, books ----------------------------------------------------------------------

def scroll(paper=PARCHMENT, ribbon=WAX_RED, ends=None, length=16):
    """A rolled scroll: along Y, a ribbon round its middle."""
    v = grid()
    tube(v, 2.2, 0, length, lambda x, y, z: ribbon if y in (length // 2 - 1, length // 2) else paper)
    for y in (0, length - 1):
        tube(v, 1.2, y, y + 1, ends or shade(paper, .78))
    return long(v, length // 2, (0, 0, 1))


def sheet(paper=PAPER, lines=INK, seal=None, folded=False):
    """A sheet of paper in the XY plane: lines of writing, a wax seal."""
    v = grid()
    w, h = (9, 7) if folded else (10, 13)
    v.box((0, w), (0, h), (0, 1), paper)
    if lines:
        for y in range(2, h - 2, 2):
            v.box((2, w - 2 - (y % 4 == 0) * 2), (y, y + 1), (1, 2), lines)
    if folded:
        v.box((0, w), (0, 1), (1, 2), shade(paper, .85))
    if seal:
        disc(v, 1.6, 1, 2, seal, cx=w / 2, cy=h / 2 if folded else 2)
    return v, (w // 2, 0, 0), (0, 1, 0), (0, 0, 1)


def tome(cover, height=16, width=11, pages=PARCHMENT, trim=TRIM, emblem=None, thick=4):
    """A closed book lying cover up: as the kit's `book`, its colours and measures given."""
    v = grid()
    t = thick // 2
    v.box((0, width), (0, height), (-t, -t + 1), cover)
    v.box((0, width), (0, height), (t, t + 1), cover)
    v.box((0, 1), (0, height), (-t, t + 1), cover)
    v.box((1, width - 1), (1, height - 1), (-t + 1, t), pages)
    for y in (2, height - 3):
        v.box((0, 1), (y, y + 1), (-t, t + 1), trim)
    if emblem:
        e = emblem if isinstance(emblem, str) else trim
        v.box((width // 2 - 2, width // 2 + 1), (height // 2 - 2, height // 2 + 2), (t + 1, t + 2), e)
    v.box((width - 2, width), (0, height), (t, t + 1), shade(cover, .8))          # the cover's edge
    return v, (width // 2, height, 0), (0, -1, 0), (0, 0, 1)


# Food ----------------------------------------------------------------------------------------

def fruit(skin, r=4.0, stem="#5e3c1e", leaf=GREEN_LEAF, squash=1.0, ribs=None):
    """A round fruit standing on its base: an apple, a pumpkin (ribbed, squashed)."""
    v = grid()
    def color(x, y, z):
        if ribs and (math.atan2(z + .5, x + .5) * 8 / math.pi) % 2 < .6:
            return ribs
        return skin
    ball(v, (0, r * squash, 0), r, color, ry=r * squash)
    top = math.ceil(2 * r * squash)
    rod(v, top - 1, top + 2, stem, 1 if r < 6 else 2)
    if leaf:
        v.set(1, top + 1, 0, leaf)
        v.set(2, top + 1, 0, leaf)
        v.set(2, top + 2, 0, leaf)
    v.set(-1 - int(r * .5), int(r * squash) + 1, int(r * .6), shade(skin, 1.35))       # a shine
    return standing(v, top + 2)


def root(skin, leaf=GREEN_LEAF, length=14, r=2.2):
    """A root (a carrot): tapering along Y, leaves at its top end."""
    v = grid()
    tube(v, lambda y: max(.6, r * (y + 1) / length + .3), 0, length, lambda x, y, z: shade(skin, .85) if y % 4 == 1 else skin)
    for k, (x, z) in enumerate(((-1, 0), (1, 0), (0, 0), (0, 1), (1, -1))):
        for y in range(length, length + 3 + k % 3):
            v.set(x + (y - length) * x // 2, y, z, leaf)
    return long(v, length // 2, (0, 0, 1))


def loaf(crust=CRUST, top=None, length=13, width=7, height=6, braid=False, seeds=None):
    """A loaf of bread standing on its base, along X (scored, braided)."""
    v = grid()
    def color(x, y, z):
        if braid and (x + (y > height // 2) * 2) % 4 == 0:
            return shade(crust, .78)
        if not braid and y >= height - 2 and x % 3 == 0 and abs(z) < 2:
            return top or DOUGH
        if seeds and y >= height - 1 and (x * 7 + z * 3) % 5 == 0:
            return seeds
        return crust
    ball(v, (0, 0, 0), length / 2, color, ry=height, rz=width / 2, keep=lambda x, y, z: y >= 0)
    return standing(v, height)


def wedge(body="#f0c850", rind="#d89a30", holes="#c8a038"):
    """A wedge of cheese: a triangle standing on its rind side, holes in its face."""
    v = grid()
    for x in range(0, 12):
        for y in range(0, 7):
            for z in range(-4, 4):
                if z < 4 - x * 8 / 12 + 0.01 and z >= -4:
                    c = rind if y == 6 or z == -4 or x == 0 else body
                    if c == body and (x * 5 + y * 3 + z) % 9 == 0 and y < 5:
                        c = holes
                    v.set(x - 6, y, z, c)
    return standing(v, 7)


def fish(body="#7e9aa8", belly="#d8d8c8", fin="#5e7a88", spots="#a0484a", cooked=False):
    """A fish on its side (in the XY plane, thin along Z), its head up (+Y)."""
    v = grid()
    for y in range(0, 22):
        t = y / 21
        half = 4.2 * math.sin(math.pi * min(1, t * 1.05 + .08)) if y > 3 else 0
        for x in range(-rnd(half), rnd(half + .01)):
            for z in range(-1, 1):
                c = belly if x < -half * .3 else body
                if spots and (x * 3 + y * 5) % 11 == 0 and x > 0:
                    c = spots
                if cooked and (y % 5 == 2):
                    c = "#4a2a18"
                v.set(x, y, z, c)
    for x in range(-3, 4):                                          # the tail
        for y in range(0, 4 - abs(x) // 2):
            v.set(x, y, 0, fin)
            v.set(x, y, -1, fin)
    v.set(1, 18, 1, "#1a1a1a")                                      # the eye
    v.set(1, 18, -2, "#1a1a1a")
    v.box((3, 6), (11, 14), (-1, 1), fin)                           # a fin
    return long(v, 10, (1, 0, 0))


def bowl(food, chunks=None, wood="#8a5a2c", spoon=False):
    v = grid()
    tube(v, lambda y: 3.2 + y * .7, 0, 4, wood)
    tube(v, 4.5, 4, 5, wood, inner=3.6)
    tube(v, 3.6, 3, 5, lambda x, y, z: chunks if chunks and (x * 3 + z * 5) % 7 == 0 else food)
    if spoon:
        for k in range(6):
            v.set(1 + k // 2, 5 + k, -1, "#c8ccd4")
    return standing(v, 5)


def pie(crust=CRUST, filling="#b03a2a", lattice=True):
    v = grid()
    tube(v, 6.5, 0, 2, CRUST_DARK)
    tube(v, 6, 2, 3, lambda x, y, z: crust if not lattice or (x % 3 == 0 or z % 3 == 0) else filling)
    tube(v, 6.8, 2, 3, crust, inner=6)
    return standing(v, 3)


def egg(shell="#efe6d0"):
    v = grid()
    ball(v, (0, 4, 0), 3, shell, ry=4)
    return standing(v, 8)


def jar(content, lid="#e8dcc0", band="#7a5a3a", glass=GLASS, height=8):
    """A jar of honey, salve or ointment: its content through the glass, a cloth or wax lid."""
    v = grid()
    tube(v, 3.2, 0, height, lambda x, y, z: content if y < height - 2 else glass)
    tube(v, 3.6, height, height + 2, lid)
    tube(v, 3.7, height, height + 1, band)
    return standing(v, height + 2)


def bundle(cloth="#c8b48a", tie="#5e3e24", length=12, r=3.2, flat=1.0):
    """Something wrapped in cloth and tied (rations, a parcel): along Y."""
    v = grid()
    ball(v, (0, length / 2, 0), r, lambda x, y, z: tie if y in (length // 3, 2 * length // 3) else cloth, ry=length / 2, rz=r * flat)
    return long(v, length // 2, (0, 0, 1))


def sheaf(stalk="#d6b25c", head="#c89a3c", tie="#7a6248", length=20, count=9):
    """A sheaf of stalks (wheat), tied in the middle: along Y."""
    v = grid()
    pts = [(math.cos(k * 2.4) * (k % 3), math.sin(k * 2.4) * (k % 3)) for k in range(count)]
    for x, z in pts:
        for y in range(0, length):
            spread = 1 + abs(y - length * .45) / length * 1.6
            xx, zz = rnd(x * spread), rnd(z * spread * .6)
            v.set(xx, y, zz, head if y > length - 6 else stalk)
    rod(v, rnd(length * .45) - 1, rnd(length * .45) + 1, tie, 4)
    return long(v, rnd(length * .45), (1, 0, 0))


def sack(cloth="#d8c8a0", tie="#7a6248", height=12, width=5, mark=None, spill=None, neck=True):
    """A sack or pouch standing, tied at its neck; a mark on its front, what spills from it."""
    v = grid()
    ball(v, (0, height * .42, 0), width, cloth, ry=height * .45, rz=width * .85, keep=lambda x, y, z: y >= 0)
    if neck:
        tube(v, 1.8, rnd(height * .82), rnd(height * .82) + 1, tie)
        tube(v, lambda y: 1.4 + (y - height * .85) * .9, rnd(height * .86), height + 1, cloth)
    if mark:
        for x, y in mark_shape(mark if isinstance(mark, tuple) else ("dot",)):
            v.set(x, rnd(height * .4) + y, rnd(width * .85), mark[1] if isinstance(mark, tuple) and len(mark) > 1 else mark)
    if spill:
        for k, (x, z) in enumerate(((width + 1, 1), (width + 2, -1), (width + 1, -2), (width, 3))):
            ball(v, (x, 1, z), 1.1, spill)
    return standing(v, height + 1)


def mark_shape(m):
    """Small pictures on a sack's or case's front (voxel offsets)."""
    kind = m[0]
    return {
        "dot": [(0, 0), (-1, 0), (0, 1), (-1, 1)],
        "cross": [(0, -1), (0, 0), (0, 1), (-1, 0), (1, 0)],
        "bar": [(-2, 0), (-1, 0), (0, 0), (1, 0)],
        "ring": [(-1, -1), (0, -1), (1, 0), (0, 1), (-1, 1), (-2, 0)],
        "vee": [(-2, 1), (-1, 0), (0, -1), (1, 0), (2, 1)],
        "star": [(0, -2), (0, -1), (0, 0), (0, 1), (0, 2), (-2, 0), (-1, 0), (1, 0), (2, 0), (-1, -1), (1, 1), (-1, 1), (1, -1)],
    }.get(kind, [(0, 0)])


# Coins, gems, jewellery, keys ----------------------------------------------------------------

def coins(metal, edge=None, count=4):
    """A few coins lying in a little pile (in the XY plane, face +Z): each a disc with a rim and
    a raised middle, overlapping."""
    v = grid()
    edge = edge or shade(metal, .72)
    hi = shade(metal, 1.22)
    for k, (cx, cy) in enumerate(((0, 3.5), (5, 2.5), (2.5, 7), (7, 7))[:count]):
        disc(v, 3.2, k, k + 1, lambda x, y, z, cx=cx, cy=cy: edge if math.hypot(x + .5 - cx, y + .5 - cy) > 2.3 else (hi if math.hypot(x + .5 - cx, y + .5 - cy) < 1.2 else metal), cx=cx, cy=cy)
    return v, (3, 0, 0), (0, 1, 0), (0, 0, 1)


def gem(color, cut="round", size=3.5):
    """A gem standing on its point or base: round (cabochon), brilliant (a diamond's crown and
    point), pearl, rough (a crystal), drop (a teardrop), cube, prism."""
    v = grid()
    hi = shade(color, 1.45)
    if cut == "pearl":
        ball(v, (0, size, 0), size, color)
        v.set(-1, rnd(size) + 1, rnd(size) - 1, hi)
        return standing(v, rnd(size * 2))
    if cut == "cube":
        n = rnd(size)
        for x in range(-n, n):
            for y in range(0, 2 * n):
                for z in range(-n, n):
                    v.set(x, y, z, hi if x == n - 1 and y == 2 * n - 1 else color)
        return standing(v, 2 * n)
    if cut == "rough":
        for k, (x, z, h) in enumerate(((0, 0, 9), (2, 1, 6), (-2, 1, 5), (1, -2, 6), (-1, -1, 4))):
            tube(v, lambda y, h=h: max(.6, 1.4 * (1 - y / h)) + .3, 0, h, color if k % 2 == 0 else shade(color, .8), cx=x, cz=z)
        return standing(v, 9)
    h = rnd(size * 2.2)
    for y in range(0, h):
        t = y / max(1, h - 1)
        if cut == "brilliant":
            r = size * (t / .62 if t < .62 else 1 - (t - .62) / .5)
        elif cut == "drop":
            r = size * math.sin(math.pi * min(1, t * .9 + .1)) * (1.1 - t * .5)
        elif cut == "prism":
            r = size * .7
        else:
            r = size * math.sin(math.pi * (t * .8 + .1))
        r = max(r, .5)
        tube(v, r, y, y + 1, lambda x, yy, z: hi if (x + z) % 3 == 0 and yy > h * .55 else color)
    return standing(v, h)


def ring_band(metal, stone=None, signet=False, r=3.6):
    """A finger ring standing in the XY plane, its stone (or a signet's plate) on top."""
    v = grid()
    disc(v, r, 0, 1, metal, cy=r, inner=r - 1.1)
    top = rnd(2 * r)
    if signet:
        v.box((-2, 2), (top - 1, top + 1), (-1, 1), metal)
        v.box((-1, 1), (top, top + 1), (1, 2), shade(metal, .7))
    elif stone:
        ball(v, (0, top + .4, .5), 1.3, stone, ry=1.2, rz=1)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def pendant(metal, stone=None, shape="disc", chain=None, size=3.0, beads=None):
    """A pendant on its chain lying flat (XY plane, face +Z): disc, drop, scarab, heart, star,
    box (a reliquary); `beads`: a string of beads instead of a chain (a necklace)."""
    v = grid()
    chain = chain or metal
    for k in range(0, 40):                                          # the chain: a loop above it
        a = math.pi * k / 39
        x, y = rnd(5.5 * math.cos(a)), rnd(size * 2 + 6 * math.sin(a))
        v.set(x, y, 0, (beads[k % len(beads)] if beads else chain))
        if beads:
            v.set(x, y, 1, beads[k % len(beads)])
    s = size
    if shape == "disc":
        disc(v, s, 0, 2, metal, cy=s)
        if stone:
            disc(v, s * .5, 2, 3, stone, cy=s)
    elif shape == "drop":
        for y in range(0, rnd(2 * s + 1)):
            r = s * math.sin(math.pi * min(1, (y + .5) / (2 * s + 1) * 1.1)) * (1.2 - y / (2 * s + 1) * .6)
            for x in range(-rnd(r), rnd(r)):
                v.set(x, y, 0, stone or metal)
                v.set(x, y, 1, stone or metal)
        v.box((-1, 1), (rnd(2 * s), rnd(2 * s) + 1), (0, 2), metal)
    elif shape == "scarab":
        disc(v, s, 0, 2, stone or metal, cy=s)
        v.box((-rnd(s), rnd(s)), (rnd(s), rnd(s) + 1), (2, 3), metal)
        v.box((0, 1), (0, rnd(2 * s)), (2, 3), metal)
    elif shape == "heart":
        for x in range(-3, 3):
            for y in range(0, 6):
                if y < 6 - abs(x + .5) * .8 and not (y == 5 and x in (-1, 0)):
                    v.set(x, y, 0, metal)
                    v.set(x, y, 1, metal)
    elif shape == "star":
        for x, y in mark_shape(("star",)):
            v.set(x, y + 3, 0, metal)
            v.set(x, y + 3, 1, metal)
        if stone:
            v.set(0, 3, 2, stone)
    elif shape == "box":
        v.box((-3, 3), (0, 6), (0, 3), metal)
        v.box((-2, 2), (1, 5), (3, 4), stone or shade(metal, .7))
    elif shape == "brooch":
        v.cells.clear()
        disc(v, s + 1, 0, 2, metal, cy=s + 1)
        disc(v, s * .6, 2, 3, stone or shade(metal, .7), cy=s + 1)
        return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def circlet(metal, stone=None, cloth=False):
    """A circlet or headband lying flat: a ring in the XZ plane, a stone at its front."""
    v = grid()
    tube(v, 6, 0, 2 if not cloth else 3, metal, inner=4.9)
    if stone:
        ball(v, (0, 1.5, 6), 1.5, stone)
    return standing(v, 2)


def key(metal, bow="ring", length=14, teeth=2):
    """A key along Y: its bow (handle) at the bottom, the bit at the top."""
    v = grid()
    if bow == "ring":
        disc(v, 3, 0, 1, metal, cy=3, inner=1.4)
    elif bow == "trefoil":
        for cx, cy in ((-2, 3), (2, 3), (0, 5.5)):
            disc(v, 1.8, 0, 1, metal, cx=cx, cy=cy)
    else:  # square, a tag hanging from it
        v.box((-2, 3), (0, 5), (0, 1), metal)
        v.box((-1, 2), (1, 4), (0, 1), shade(metal, .6))
    v.box((0, 1), (5, length), (0, 1), metal)
    v.box((0, 1), (5, length), (-1, 0), shade(metal, .8))
    for k in range(teeth):
        v.box((1, 3), (length - 2 - k * 3, length - 1 - k * 3), (-1, 1), metal)
    return v, (0, 2, 0), (0, 1, 0), (1, 0, 0)


# Wands, rods, staffs -------------------------------------------------------------------------

def wand(wood="#7a4a2a", tip="#e8e0ff", band=None, length=22, tip_shape="point"):
    v = grid()
    v.box((0, 1), (0, length), (0, 1), wood)
    v.box((-1, 1), (0, 5), (-1, 1), shade(wood, .75))                 # the grip
    if band:
        v.box((-1, 1), (5, 6), (-1, 1), band)
    if tip_shape == "orb":
        ball(v, (.5, length + 1, .5), 1.5, tip)
    elif tip_shape == "star":
        for x, y in ((0, 0), (-1, 0), (1, 0), (0, 1), (0, -1)):
            v.set(x, length + 1 + y, 0, tip)
    else:
        v.box((0, 1), (length, length + 2), (0, 1), tip)
    return long(v, 3)


def rod_of(metal, head, length=28, head_shape="knob", gem_color=None):
    v = grid()
    rod(v, 0, length, metal)
    for y in (4, 8):
        rod(v, y, y + 1, shade(metal, .7), 4)
    if head_shape == "knob":
        ball(v, (0, length + 1.5, 0), 2.6, head)
    elif head_shape == "flanged":
        for k in range(4):
            a = k * math.pi / 2
            for y in range(length - 4, length + 2):
                v.set(rnd(2 * math.cos(a)), y, rnd(2 * math.sin(a)), head)
    elif head_shape == "crown":
        tube(v, 2.6, length, length + 3, head, inner=1.2)
    if gem_color:
        ball(v, (0, length + 2, 0), 1.3, gem_color)
    return long(v, 4)


def staff_of(wood, top, length=88, top_shape="crystal", band=None):
    """A staff (like the quarterstaff) with something at its top."""
    v = grid()
    rod(v, 0, length, wood)
    rod(v, length // 2 - 5, length // 2 + 5, band or LEATHER_DARK)
    if top_shape == "crystal":
        for y in range(0, 8):
            tube(v, max(.6, 2.2 * math.sin(math.pi * (y + .5) / 8)), length + y, length + y + 1, top)
        tube(v, 2.6, length - 2, length, shade(wood, .7))
    elif top_shape == "curl":
        for k in range(14):
            a = k / 13 * math.pi * 1.4
            v.set(rnd(3 * math.sin(a)), length + rnd(3 - 3 * math.cos(a)), 0, wood)
            v.set(rnd(3 * math.sin(a)), length + rnd(3 - 3 * math.cos(a)), -1, wood)
        ball(v, (0, length + 3, 0), 1.6, top)
    elif top_shape == "fork":
        for s in (-1, 1):
            for y in range(0, 7):
                v.set(s * (1 + y // 2), length + y, 0, wood)
                v.set(s * (1 + y // 2), length + y, -1, wood)
        ball(v, (0, length + 2, 0), 1.5, top)
    elif top_shape == "orb":
        ball(v, (0, length + 3, 0), 3, top)
    elif top_shape == "leaves":
        for k in range(7):
            ball(v, (rnd(2.5 * math.cos(k)), length + 2 + k % 3, rnd(2.5 * math.sin(k))), 1.5, top)
    elif top_shape == "snake":
        for y in range(0, 10):
            v.set(rnd(2 * math.sin(y * .9)), length - 10 + y * 2, 1, top)
            v.set(rnd(2 * math.sin(y * .9)), length - 9 + y * 2, 1, top)
        ball(v, (0, length + 2, 0), 2, top, ry=1.5)
    return v, (0, length // 2, 0), (0, 1, 0), (0, 0, 1)


# Rope, chain, string -------------------------------------------------------------------------

def coil(color, thick=2, r=7.0, turns=3, link=None, end=None):
    """A coil of rope (or chain) lying flat: loops in the XY plane, its face +Z, a loose end."""
    v = grid()
    for t in range(turns):
        rr = r - t * (thick + 1)
        for k in range(0, 160):
            a = 2 * math.pi * k / 160
            x, y = rr * math.cos(a), rr + r - rr + rr * math.sin(a)
            c = (link if link and (k // 3) % 2 else color) if link else (shade(color, .8) if k % 12 < 2 else color)
            for dx in range(thick):
                v.set(rnd(x) + dx * 0, rnd(y), t % 2 - dx, c)
                if thick > 1:
                    v.set(rnd(x * (rr - 1) / rr), rnd(r + (rr - 1) * math.sin(a)), t % 2, c)
    for k in range(8):                                              # the loose end
        v.set(rnd(r) + 1 + k, rnd(r * .3) - k // 3, 0, end or color)
        if thick > 1:
            v.set(rnd(r) + 1 + k, rnd(r * .3) - k // 3 + 1, 0, end or color)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


# Lights --------------------------------------------------------------------------------------

def candle(wax="#efe6d0", holder=BRASS, flame=FLAME, height=9):
    v = grid()
    tube(v, 3.4, 0, 1, holder)
    tube(v, 1.4, 1, height, wax)
    v.set(0, height, 0, INK)
    ball(v, (.5, height + 2, .5), 1.0, flame, ry=1.6)
    for y in range(1, 4):                                           # the dish's ring handle
        v.set(4, y, 0, holder)
    return v, (0, 2, 0), (0, 1, 0), (0, 0, 1)


def oil_lamp(body=BRASS, flame=FLAME):
    """An oil lamp: a flat pot with a spout, a flame at its tip, a ring to hold it by."""
    v = grid()
    ball(v, (0, 2.5, 0), 5.5, body, ry=2.8, rz=4, keep=lambda x, y, z: y >= 0)
    for x in range(4, 8):
        v.set(x, 2 + (x - 4) // 2, 0, body)
        v.set(x, 2 + (x - 4) // 2, -1, body)
    ball(v, (8.5, 5.5, -.5), 1, flame, ry=1.6)
    for y in range(3, 7):                                           # the ring
        v.set(-5 - (y in (4, 5)), y, 0, body)
    tube(v, 1.2, 4, 5, shade(body, .7))
    return standing(v, 6, (1, 0, 0))


def lantern_of(frame=METAL_DARK, glow=GLOW, length=24, shutter=None):
    """The kit's lantern in other colours; `shutter`: a bullseye lantern's hood and lens."""
    v, grip, axis, front = lantern(length)
    for k, c in list(v.cells.items()):
        if c == METAL_DARK:
            v.cells[k] = frame
        elif c == GLOW:
            v.cells[k] = glow
    if shutter:
        for (x, y, z), c in list(v.cells.items()):
            if c == glow and z < 2:
                v.cells[(x, y, z)] = shutter
        ball(v, (0, (length - 8) / 2, 4.5), 2.2, glow, ry=2.2, rz=1)
    return v, grip, axis, front


# Bags, boxes, cases --------------------------------------------------------------------------

def chest_box(wood="#8a5a2c", band=METAL_DARK, width=14, depth=9, height=9, lock=TRIM, round_lid=True):
    """A small chest (or box) standing: banded, a lock at its front."""
    v = grid()
    w, d = width // 2, depth // 2
    v.box((-w, w), (0, height - 3), (-d, d), wood)
    for y in range(height - 3, height + (1 if round_lid else 0)):
        dd = d if not round_lid else rnd(d * math.sqrt(max(0, 1 - ((y - height + 3) / 4) ** 2)) + .3)
        v.box((-w, w), (y, y + 1), (-dd, dd), wood)
    for x in (-w, -w + 1, w - 2, w - 1):
        for (xx, y, z), c in list(v.cells.items()):
            if xx == x and (z in (-d, d - 1) or y >= height - 1):
                v.cells[(xx, y, z)] = band
    v.box((-1, 1), (height - 5, height - 2), (d, d + 1), lock)
    return standing(v, height)


def case(color, latch=BRASS, width=14, height=10, depth=5, mark=None, mark_color=None, strap=None):
    """A small case of tools or supplies standing on its edge: a handle on top, latches, and a
    picture on its front telling what is inside."""
    v = grid()
    w = width // 2
    v.box((-w, w), (0, height), (-depth // 2, depth - depth // 2), color)
    v.box((-w, w), (height // 2, height // 2 + 1), (-depth // 2, depth - depth // 2), shade(color, .75))   # the lid's seam
    for x in (-w + 2, w - 3):
        v.box((x, x + 1), (height // 2 - 1, height // 2 + 2), (depth - depth // 2, depth - depth // 2 + 1), latch)
    for x in range(-3, 3):                                          # the handle
        v.set(x, height + (1 if abs(x + .5) < 2.5 else 0), 0, LEATHER_DARK)
    if strap:
        v.box((-w, w), (2, 3), (-depth // 2 - 1, depth - depth // 2 + 1), strap)
    if mark:
        for x, y in mark if isinstance(mark, list) else mark_shape((mark,)):
            v.set(x, height // 2 + 2 + y, depth - depth // 2, mark_color or latch)
    return standing(v, height + 1)


def quiver(leather=LEATHER, tips="#e8e0d0", count=5, length=20, case_only=False, heads=None):
    """A quiver along Y: arrows' fletching out of its top."""
    v = grid()
    tube(v, 2.6, 0, length, lambda x, y, z: LEATHER_DARK if y in (2, length - 3) else leather)
    if not case_only:
        for k in range(count):
            x, z = rnd(1.6 * math.cos(k * 2.1)), rnd(1.6 * math.sin(k * 2.1))
            for y in range(length, length + 5):
                v.set(x, y, z, tips if y > length + 1 else WOOD)
    elif heads:
        tube(v, 2.6, length, length + 1, heads)
    return long(v, length // 2, (0, 0, 1))


def tube_case(color, cap=LEATHER_DARK, length=20, r=2.6):
    """A map or scroll case: a tube with caps, along Y."""
    v = grid()
    tube(v, r, 0, length, color)
    for y0 in (0, length - 3):
        tube(v, r + .5, y0, y0 + 3, cap)
    return long(v, length // 2, (0, 0, 1))


# Adventuring gear ----------------------------------------------------------------------------

def bedroll(cloth="#5a6a3a", strap=LEATHER_DARK, length=22, r=4.2, blanket=False):
    """A rolled bedroll (along Y), two straps round it; `blanket`: a folded blanket instead."""
    v = grid()
    if blanket:
        for y in range(0, 14):
            for x in range(-6, 6):
                for z in range(-2, 2):
                    v.set(x, y, z, strap if y in (3, 10) else (shade(cloth, .8) if z == 1 and x % 4 == 0 else cloth))
        return v, (0, 7, 0), (0, 1, 0), (1, 0, 0)
    tube(v, r, 0, length, lambda x, y, z: strap if y in (4, 5, length - 6, length - 5) else (shade(cloth, .8) if math.hypot(x + .5, z + .5) < r - 1 and y in (0, length - 1) else cloth))
    return long(v, length // 2, (0, 0, 1))


def crowbar(metal=IRON, length=30):
    v = grid()
    rod(v, 3, length - 3, metal)
    for k in range(4):                                              # the claw, bent over
        v.box((k, k + 2), (length - 4 + k // 2, length - 3 + k // 2), (-1, 1), metal)
    v.box((4, 6), (length - 4, length - 2), (-1, 1), shade(metal, .8))
    v.box((-1, 0), (0, 3), (-1, 1), metal)                          # the flat end
    v.box((0, 1), (1, 3), (-1, 1), metal)
    return long(v, 10)


def spike(metal=IRON, length=12, eye=False, head=True):
    """An iron spike or a piton (an eye at its head)."""
    v = grid()
    for y in range(0, length):
        w = 1 if y < 3 else 2
        v.box((0, w), (y, y + 1), (0, w), metal)
    if eye:
        disc(v, 2.4, 0, 1, metal, cx=1, cy=length + 2, inner=1.1)
    elif head:
        v.box((-1, 3), (length, length + 1), (-1, 3), shade(metal, .8))
    return long(v, length // 2)


def tent(cloth="#a89a6a", pole=WOOD, length=22):
    """A folded tent: a long bundle, its poles out of one end."""
    v = grid()
    ball(v, (0, length / 2, 0), 4.5, lambda x, y, z: LEATHER_DARK if y in (5, length - 6) else cloth, ry=length / 2, rz=3.5)
    for x in (-1, 1):
        for y in range(length - 2, length + 5):
            v.set(x, y, 0, pole)
    return long(v, length // 2, (0, 0, 1))


def quill(feather="#efe8d8", nib=INK, length=18):
    v = grid()
    v.box((0, 1), (0, length), (0, 1), shade(feather, .8))
    for y in range(5, length):
        w = rnd(2.4 * math.sin(math.pi * (y - 5) / (length - 5)))
        v.box((-w, 0), (y, y + 1), (0, 1), feather)
        v.box((1, 1 + w // 2), (y, y + 1), (0, 1), feather)
    v.box((0, 1), (0, 2), (0, 1), nib)
    return long(v, 3)


def stick(color, length=8, w=2):
    v = grid()
    v.box((0, w), (0, length), (0, w), color)
    return long(v, length // 2)


def hand_mirror(frame=IRON, glass="#d8e4ec"):
    v = grid()
    disc(v, 4.5, 0, 1, frame, cy=12)
    disc(v, 3.5, 1, 2, glass, cy=12)
    v.box((-1, 1), (0, 8), (0, 1), frame)
    return v, (0, 3, 0), (0, 1, 0), (0, 0, 1)


def magnifier(frame=BRASS, glass="#cfe6f0"):
    v = grid()
    disc(v, 4.5, 0, 1, frame, cy=12, inner=3.3)
    disc(v, 3.4, 0, 1, glass, cy=12)
    v.box((-1, 1), (0, 8), (0, 1), WOOD_DARK)
    return v, (0, 3, 0), (0, 1, 0), (0, 0, 1)


def hourglass(frame=WOOD_DARK, sand="#e2c88a", glass=GLASS):
    v = grid()
    for y0 in (0, 13):
        tube(v, 4, y0, y0 + 1, frame)
    for x, z in ((-3, -3), (2, -3), (-3, 2), (2, 2)):
        v.box((x, x + 1), (1, 13), (z, z + 1), frame)
    for y in range(1, 13):
        r = .6 + abs(y - 6.5) * .4
        tube(v, r, y, y + 1, sand if (y < 4 or 7 <= y < 9) else glass)
    return standing(v, 14)


def bell(metal=BRASS, handle=WOOD):
    v = grid()
    tube(v, lambda y: 4.5 - y * .32, 0, 9, metal)
    tube(v, 4.6, 0, 1, shade(metal, .8))
    rod(v, 9, 14, handle)
    return v, (0, 12, 0), (0, -1, 0), (0, 0, 1)


def barrel(wood=WOOD, hoop=METAL_DARK, height=16, r=6):
    v = grid()
    tube(v, lambda y: r - abs(y - height / 2) * .12, 0, height, lambda x, y, z: hoop if y in (2, height - 3) else (shade(wood, .82) if (math.atan2(z, x) * 6) % 1 < .25 else wood))
    tube(v, r - 1.6, height - 1, height, shade(wood, .7))
    return standing(v, height)


def basket(wicker="#c8a060", height=8, r=6.0, handle=True, content=None):
    v = grid()
    tube(v, lambda y: r - (height - y) * .15, 0, height, lambda x, y, z: shade(wicker, .8) if (x + y + z) % 2 else wicker, inner=r - 1.3)
    tube(v, r - 1.6, 0, 1, wicker)
    if content:
        for k in range(5):
            ball(v, (rnd(2 * math.cos(k * 1.3)), height - 1, rnd(2 * math.sin(k * 1.3))), 1.6, content[k % len(content)])
    if handle:
        for k in range(17):
            a = math.pi * k / 16
            v.set(rnd(r * math.cos(a)), height + rnd(6 * math.sin(a)), 0, shade(wicker, .85))
    return standing(v, height)


def bucket(wood=WOOD, hoop=METAL_DARK):
    v = grid()
    tube(v, lambda y: 4.5 + y * .1, 0, 9, lambda x, y, z: hoop if y in (1, 7) else wood, inner=3.6)
    tube(v, 4.2, 0, 1, wood)
    for k in range(13):
        a = math.pi * k / 12
        v.set(rnd(5.5 * math.cos(a)), 9 + rnd(4 * math.sin(a)), 0, hoop)
    return v, (0, 13, 0), (0, -1, 0), (0, 0, 1)


def pot(metal=IRON, lid=True, legs=True):
    v = grid()
    ball(v, (0, 4, 0), 5.5, metal, ry=4.5, keep=lambda x, y, z: 0 <= y <= 7)
    tube(v, 4.6, 7, 8, shade(metal, .75))
    if lid:
        ball(v, (0, 8, 0), 4, metal, ry=1.5, keep=lambda x, y, z: y >= 8)
        v.set(0, 10, 0, shade(metal, .7))
    for s in (-1, 1):
        v.set(s * 6 - (s < 0), 6, 0, metal)
    return standing(v, 10)


def ladder(wood=WOOD, length=60, width=8):
    v = grid()
    for x in (-width // 2, width // 2 - 1):
        v.box((x, x + 1), (0, length), (0, 2), wood)
    for y in range(3, length, 6):
        v.box((-width // 2, width // 2), (y, y + 1), (0, 1), shade(wood, .8))
    return long(v, length // 2, (0, 0, 1))


def padlock(body=IRON, shackle=METAL):
    v = grid()
    v.box((-3, 3), (0, 6), (-1, 2), body)
    v.set(0, 3, 2, INK)
    v.set(0, 2, 2, INK)
    for k in range(11):
        a = math.pi * k / 10
        v.set(rnd(2.5 * math.cos(a)) - (k > 5), 6 + rnd(4 * math.sin(a)), 0, shackle)
    return standing(v, 10)


def manacles(metal=IRON, chain=METAL_DARK):
    v = grid()
    for cx in (-5, 5):
        disc(v, 3.4, 0, 2, metal, cx=cx, cy=3.4, inner=2.2)
    for x in range(-2, 3):
        v.set(x, 3 + (x % 2), 0, chain)
    return v, (0, 0, 0), (1, 0, 0), (0, 0, 1)


def scales(metal=BRASS):
    """A merchant's balance: a beam on a post, two pans."""
    v = grid()
    v.box((-3, 3), (0, 1), (-3, 3), WOOD_DARK)
    rod(v, 1, 12, metal)
    v.box((-8, 8), (12, 13), (0, 1), metal)
    for x in (-7, 7):
        for y in range(6, 12):
            v.set(x, y, 0, METAL_DARK)
        tube(v, 2.6, 5, 6, metal, cx=x + .5, cz=.5)
    return standing(v, 13, (0, 0, 1))


def shovel(wood=WOOD, blade=IRON, length=44):
    v = grid()
    rod(v, 0, length - 10, wood)
    v.box((-2, 2), (0, 2), (-1, 1), wood)                           # the grip's cross piece
    for y in range(length - 10, length):
        w = 3 if y < length - 2 else 2
        v.box((-w, w), (y, y + 1), (0, 1), blade)
    return long(v, 6, (0, 0, 1))


def spyglass(brass=BRASS, leather=LEATHER_DARK, length=20):
    v = grid()
    tube(v, 1.5, 0, 7, brass)
    tube(v, 2.0, 7, 14, leather)
    tube(v, 2.5, 14, length, brass)
    tube(v, 1.6, length - 1, length, "#9ad0e0")
    return long(v, 10, (0, 0, 1))


def tinderbox(tin="#9aa0a8"):
    v = grid()
    v.box((-4, 4), (0, 4), (-3, 3), tin)
    v.box((-4, 4), (3, 4), (-3, 3), shade(tin, .8))
    v.box((-2, 3), (4, 5), (-1, 1), "#b0302a")                       # flint and steel
    return standing(v, 5)


def whetstone(stone="#8a8a92"):
    v = grid()
    v.box((-6, 6), (0, 3), (-2, 2), stone)
    v.box((-6, 6), (2, 3), (-2, 2), shade(stone, 1.15))
    return standing(v, 3, (0, 0, 1))


def soap(color="#e8d8b8"):
    v = grid()
    ball(v, (0, 0, 0), 4.5, color, ry=3, rz=3, keep=lambda x, y, z: y >= 0)
    return standing(v, 3)


def dice(color="#efe8d8", pips=INK):
    v = grid()
    v.box((-5, -1), (0, 4), (-2, 2), color)
    v.box((1, 5), (0, 4), (-1, 3), color)
    for (x, y, z) in ((-3, 2, 2), (2, 1, 3), (3, 2, 3), (4, 3, 3), (-4, 4, 0), (3, 4, 1)):
        v.set(x, y, z, pips)
    return standing(v, 4)


def cards(back="#7a2a2a", face="#efe8d8"):
    """A deck of cards lying face down, one card turned up beside it."""
    v = grid()
    v.box((-4, 3), (0, 10), (0, 2), face)
    v.box((-4, 3), (0, 10), (2, 3), back)
    for x, y in ((-2, 3), (0, 3), (-1, 4), (-2, 6), (0, 6), (-1, 5)):     # the back's pattern
        v.set(x, y, 3, shade(back, 1.35))
    v.box((4, 10), (1, 10), (0, 1), face)
    for x, y in ((7, 4), (6, 5), (8, 5), (7, 6)):                       # a red diamond on the turned one
        v.set(x, y, 1, WAX_RED)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def abacus(wood=WOOD_DARK, beads=("#b0302a", "#e8d8b8", "#3a6a9a")):
    v = grid()
    v.box((-7, 7), (0, 1), (0, 2), wood)
    v.box((-7, 7), (11, 12), (0, 2), wood)
    for x in (-7, 6):
        v.box((x, x + 1), (0, 12), (0, 2), wood)
    for k, y in enumerate((3, 5, 7, 9)):
        v.box((-6, 6), (y, y + 1), (0, 1), METAL_DARK)
        for x in range(-6, -6 + 3 + k):
            v.set(x, y, 1, beads[k % 3])
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def grappling_hook(metal=IRON, rope="#c8a870"):
    v = grid()
    rod(v, 0, 14, metal)
    for k in range(3):
        a = k * 2 * math.pi / 3
        for t in range(7):
            r = 1 + t * .7
            y = 12 + (t if t < 4 else 7 - t) - 4
            v.set(rnd(r * math.cos(a)), y + 2 - (t > 4) * 2, rnd(r * math.sin(a)), metal)
    disc(v, 1.8, 0, 1, metal, cy=-1.5, inner=.8)
    for k in range(6):
        v.set(1 + k // 2, -3 - k, 0, rope)
    return long(v, 4, (1, 0, 0))


def trap_jaws(metal=IRON):
    """A hunting trap lying flat: two jaws with teeth, a chain."""
    v = grid()
    disc(v, 7, 0, 1, metal, cy=7, inner=5.6)
    for k in range(16):
        a = 2 * math.pi * k / 16
        v.set(rnd(5 * math.cos(a)), rnd(7 + 5 * math.sin(a)), 1, METAL)
    v.box((-1, 1), (5, 9), (0, 1), METAL_DARK)
    for y in range(-5, 0):
        v.set(0, y, 0, METAL_DARK)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def caltrops(metal=IRON):
    v = grid()
    for cx, cz in ((-3, -2), (3, -1), (0, 3), (-1, -5), (4, 4)):
        for d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, 0, 1), (0, 0, -1)):
            for k in range(3):
                v.set(cx + d[0] * k, 1 + d[1] * k, cz + d[2] * k, metal if k < 2 else METAL)
    return standing(v, 4)


def pulley(wood=WOOD, rope="#c8a870"):
    """A block and tackle: two blocks, a hook, rope between them."""
    v = grid()
    for y0 in (0, 12):
        v.box((-3, 3), (y0, y0 + 6), (-2, 2), wood)
        disc(v, 2, -2, 2, METAL_DARK, cy=y0 + 3)
    for x in (-1, 1):
        v.box((x, x + 1), (6, 12), (0, 1), rope)
    for k in range(5):
        v.set(rnd(2 * math.sin(k)), 18 + k, 0, METAL_DARK)
    return long(v, 9, (0, 0, 1))


def ram(wood="#6e4a2a", cap=IRON, length=40):
    v = grid()
    tube(v, 3.6, 0, length, lambda x, y, z: shade(wood, .8) if y % 7 == 0 else wood)
    tube(v, 4.2, length - 6, length + 1, cap)
    for y in (10, 24):
        for x in range(-6, 7):
            if abs(x) > 3:
                v.set(x, y, 0, cap)
                v.set(x, y + 1, 0, cap)
    return long(v, 17, (1, 0, 0))


def censer(metal=BRASS, smoke="#c8c8d0"):
    v = grid()
    ball(v, (0, 4, 0), 4, lambda x, y, z: shade(metal, .7) if y == 4 or (x + z) % 3 == 0 and y > 4 else metal)
    for x in (-3, 3):
        for y in range(8, 16):
            v.set(x - (x > 0) * (y - 8) // 3 + (x < 0) * (y - 8) // 3, y, 0, METAL_DARK)
    disc(v, 1.6, -1, 0, METAL_DARK, cy=17, inner=.6)
    ball(v, (1, 10, 2), 1.4, smoke)
    return v, (0, 16, 0), (0, -1, 0), (0, 0, 1)


def incense_block(color="#8a4a3a"):
    v = grid()
    v.box((-4, 4), (0, 3), (-3, 3), color)
    v.box((-3, 3), (3, 4), (-2, 2), shade(color, 1.2))
    return standing(v, 4)


def alms_box(wood=WOOD, trim=BRASS):
    v = grid()
    v.box((-5, 5), (0, 8), (-4, 4), wood)
    v.box((-2, 2), (8, 9), (-1, 1), INK)
    for x in (-5, 4):
        v.box((x, x + 1), (0, 8), (4, 5), trim)
    disc(v, 1.5, 4, 5, trim, cy=4)
    return standing(v, 9)


def whistle(metal=METAL, cord="#b0302a"):
    v = grid()
    tube(v, 1.2, 0, 7, metal)
    v.box((-1, 1), (5, 6), (1, 2), INK)
    for k in range(6):
        v.set(-2 - k // 2, -1 - k, 0, cord)
    return long(v, 3, (0, 0, 1))


def knife(blade=METAL, handle=WOOD, length=16):
    v = grid()
    v.box((-1, 1), (0, 6), (0, 1), handle)
    for y in range(6, length):
        w = 2 if y < length - 3 else 1
        v.box((-1, -1 + w), (y, y + 1), (0, 1), blade)
    return long(v, 3)


def drum(shell="#a0442a", skin="#e8dcc0", rope="#d8c8a0"):
    v = grid()
    tube(v, 5.5, 0, 9, lambda x, y, z: rope if (x + y) % 4 == 0 and 1 < y < 8 else shell)
    tube(v, 5.8, 9, 10, skin)
    tube(v, 5.8, 0, 1, shade(shell, .7))
    return standing(v, 10)


# Clothes and armour, folded ------------------------------------------------------------------

def folded(main, trim=None, collar=None, width=14, length=12, thick=4, pattern=None, belt=None, skirt=None, shoulders=None):
    """Clothes or armour laid down folded: a flat bundle (XY plane, face +Z) with a collar at
    the top, trim, a pattern on its face (quilted, mail, scales, studs, plates, fur, stripes),
    a belt across it, a skirt's hem below, shoulder pieces."""
    v = grid()
    w = width // 2
    def face(x, y):
        if pattern == "mail":
            return shade(main, .78) if (x + y) % 2 else main
        if pattern == "scales":
            return shade(main, .72) if (y % 3 == 0) or ((x + (y // 3)) % 3 == 0 and y % 3 == 2) else main
        if pattern == "studs":
            return METAL if x % 3 == 1 and y % 3 == 1 else main
        if pattern == "plates":
            return shade(main, .7) if y % 4 == 0 else main
        if pattern == "quilted":
            return shade(main, .82) if x % 4 == 0 or y % 4 == 0 else main
        if pattern == "fur":
            return shade(main, .8 + ((x * 7 + y * 3) % 5) * .08)
        if pattern == "stripes":
            return trim if x % 4 == 0 and trim else main
        if pattern == "strips":
            return shade(main, .72) if x % 3 == 0 else main
        if pattern == "rings":
            return shade(main, .7) if (x % 2 == 0 and y % 2 == 0) else main
        return main
    for x in range(-w, w):
        for y in range(0, length):
            for z in range(0, thick):
                edge = (x in (-w, w - 1) or y == 0) and trim and pattern != "stripes"
                v.set(x, y, z, trim if edge else (face(x, y) if z == thick - 1 else shade(main, .85)))
    if collar:
        for x in range(-3, 3):
            v.set(x, length - 1, thick, collar)
        v.set(-3, length - 2, thick, collar)
        v.set(2, length - 2, thick, collar)
    if belt:
        v.box((-w, w), (length // 3, length // 3 + 1), (thick, thick + 1), belt)
        v.box((-1, 1), (length // 3 - 1, length // 3 + 2), (thick + 1, thick + 2), BRASS)
    if skirt:
        for y in range(-4, 0):
            ww = w - 1 + (-y) // 2
            v.box((-ww, ww), (y, y + 1), (0, thick - 1), skirt)
    if shoulders:
        for x0 in (-w - 3, w):
            v.box((x0, x0 + 3), (length - 5, length), (0, thick + 1), shoulders)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def helm(metal=IRON, kind="helmet", trim=None, plume=None, gem_color=None):
    """Headgear standing: a helmet (dome and nose guard), a leather cap, a wide hat, a hood (the wool hood: `kind` "hood")."""
    v = grid()
    if kind == "hat":
        tube(v, 8, 0, 1, metal)
        ball(v, (0, 1, 0), 4.5, metal, ry=6, keep=lambda x, y, z: y >= 1)
        tube(v, 4.6, 1, 2, trim or shade(metal, .7))
        return standing(v, 7)
    if kind == "hood":
        # A soft hood as it stands on a head: a tall cowl with a little point at the back of the crown, the face's opening in front
        # (its inside in the cloth's shadow), a short cape round its foot that lies on the shoulders.
        inside = shade(metal, .5)
        ball(v, (0, 0, -.5), 6, lambda x, y, z: inside if z >= 1 and abs(x + .5) <= 3.5 and 1 <= y <= 7 else metal, ry=9, rz=6.5,
             keep=lambda x, y, z: y >= 1 and not (z >= 3 and abs(x + .5) <= 3 and 2 <= y <= 6))
        ball(v, (0, 7.5, -3.5), 2.4, metal)
        tube(v, 7.5, 0, 2, trim or shade(metal, .85), cz=-.5)
        return standing(v, 10)
    ball(v, (0, 0, 0), 5.5, lambda x, y, z: trim if trim and y == 0 else metal, ry=7, keep=lambda x, y, z: y >= 0 and not (y < 4 and z > 2 and abs(x) < 3 and kind == "helmet"))
    if kind == "helmet":
        v.box((0, 1), (0, 5), (5, 6), shade(metal, .8))
        tube(v, 5.8, 0, 1, shade(metal, .8))
    if plume:
        for y in range(6, 10):
            v.box((0, 1), (y, y + 1), (-3 + y - 6, 1 + y - 6), plume)
    if gem_color:
        ball(v, (0, 4, 5), 1.3, gem_color)
    return standing(v, 7)


def boots(leather="#5e3e24", sole="#3a2a1a", cuff=None, wing=None, height=8, low=False):
    """A pair of boots standing side by side, their toes to the right (+X) so their shape shows;
    slippers when `low`; wings at the heels."""
    v = grid()
    h = 3 if low else height
    for cz in (-3, 2):
        v.box((-3, 6), (0, 1), (cz - 1, cz + 2), sole)
        v.box((-3, 6), (1, 3), (cz - 1, cz + 2), leather)
        v.box((5, 6), (1, 2), (cz - 1, cz + 2), shade(leather, 1.2))
        v.box((-3, 1), (3, h), (cz - 1, cz + 2), leather)
        if cuff:
            v.box((-4, 2), (h - 1, h), (cz - 1, cz + 2), cuff)
        if wing:
            for k in range(4):
                v.set(-4 - k // 2, h - 3 + k, cz, wing)
                v.set(-4 - k // 2, h - 4 + k, cz, wing)
    return standing(v, h)


def gloves(leather=LEATHER, cuff=None, metal=False, pair=True):
    """A pair of gloves (gauntlets, bracers) lying flat, fingers up."""
    v = grid()
    for cx in ((-4, 4) if pair else (0,)):
        v.box((cx - 2, cx + 2), (0, 7), (0, 2), cuff or leather)
        v.box((cx - 2, cx + 2), (2, 7), (0, 2), leather)
        for k in range(4 if not metal else 2):
            v.box((cx - 2 + k * (4 // (4 if not metal else 2)), cx - 1 + k * (4 // (4 if not metal else 2))), (7, 10), (0, 2), leather)
        v.box((cx + 2, cx + 3), (4, 7), (0, 2), leather)
        if metal:
            for y in (3, 5):
                v.box((cx - 2, cx + 2), (y, y + 1), (2, 3), shade(leather, .75))
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def bracers(leather=LEATHER, trim=BRASS):
    v = grid()
    for cx in (-4, 4):
        for y in range(0, 8):
            for x in range(-2, 2):
                for z in range(0, 3):
                    v.set(cx + x, y, z, trim if y in (0, 7) else leather)
        v.box((cx - 1, cx + 1), (3, 5), (3, 4), trim)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def belt(leather=LEATHER, buckle=BRASS, r=6.0, gem_color=None):
    """A belt rolled up lying flat, its buckle out."""
    v = grid()
    disc(v, r, 0, 3, leather, cy=r, inner=r - 4)
    v.box((int(r) - 1, int(r) + 3), (int(r) - 2, int(r) + 2), (0, 4), buckle)
    v.box((int(r), int(r) + 2), (int(r) - 1, int(r) + 1), (3, 4), leather)
    if gem_color:
        v.set(int(r) + 1, int(r), 4, gem_color)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def cloak(cloth=CLOAK, lining=None, clasp=BRASS, width=14, length=14, hood=True):
    """A folded cloak lying flat: its hood at the top, the clasp."""
    v = grid()
    w = width // 2
    for x in range(-w, w):
        for y in range(0, length):
            for z in range(0, 3):
                v.set(x, y, z, (lining or shade(cloth, .8)) if z == 0 or (y == 0) else (shade(cloth, .85) if (x + 100) % 4 == 0 else cloth))
    if hood:
        ball(v, (0, length, 1.5), 4, cloth, ry=3, rz=2.5)
    v.box((-1, 1), (length - 2, length), (3, 4), clasp)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def goggles(lens="#4a8a6a", strap=LEATHER_DARK, frame=BRASS):
    v = grid()
    for cx in (-3.5, 3.5):
        disc(v, 2.4, 0, 2, frame, cx=cx, cy=3)
        disc(v, 1.6, 2, 3, lens, cx=cx, cy=3)
    for x in range(-9, 9):
        if abs(x) > 5:
            v.set(x, 3, 0, strap)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def saddle(leather="#7a4a2a", seat="#5e3420", stirrup=METAL_DARK):
    v = grid()
    for x in range(-7, 7):
        for z in range(-5, 5):
            y = rnd(3 + abs(z) * .3 - (abs(x) < 4) * 1)
            for yy in range(0, y):
                v.set(x, yy, z, leather if yy < y - 1 or abs(x) > 3 else seat)
    v.box((-8, -6), (3, 7), (-1, 1), leather)                         # pommel
    for z in (-6, 5):                                               # the stirrups, at its sides
        v.box((-1, 1), (0, 3), (z, z + 1), stirrup)
        v.box((-2, 2), (0, 1), (z, z + 1), stirrup)
    return standing(v, 7)


# Ammunition ----------------------------------------------------------------------------------

def arrows(head=METAL, fletch="#e8e0d0", shaft=WOOD, length=28, count=4, tie=LEATHER_DARK):
    """A bundle of arrows (or bolts) along Y, tied in the middle."""
    v = grid()
    for k in range(count):
        x = (k - count // 2) * 2
        v.box((x, x + 1), (3, length - 4), (0, 1), shaft)
        for y in range(length - 4, length):
            v.box((x, x + 1), (y, y + 1), (-1 + (y == length - 1), 2 - (y == length - 1)), head)
        for y in range(0, 5):
            v.box((x - 1, x + 2), (y, y + 1), (0, 1), fletch)
    v.box((-count - 1, count), (length // 2 - 1, length // 2 + 1), (-1, 2), tie)
    return long(v, length // 2)


def bullets(lead="#7a7e88", count=5):
    v = grid()
    for k, (x, z) in enumerate(((0, 0), (3, 1), (-3, 1), (1, -3), (-2, -3))[:count]):
        ball(v, (x, 1.5, z), 1.5, lead if k % 2 else shade(lead, 1.15))
    return standing(v, 3)


def needles(metal=METAL, count=5, length=10):
    v = grid()
    for k in range(count):
        v.box((k * 2 - count, k * 2 - count + 1), (0, length), (0, 1), metal)
        v.box((k * 2 - count, k * 2 - count + 1), (0, 2), (0, 1), "#b0302a")
    return long(v, length // 2)


# Instruments ---------------------------------------------------------------------------------

def lute(wood="#b07038", neck=WOOD_DARK, length=36, body_r=7.0, viol=False):
    v = grid()
    ball(v, (0, body_r, 0), body_r, lambda x, y, z: shade(wood, .8) if z < 0 else wood, ry=body_r * (1.2 if viol else 1), rz=2.5)
    disc(v, 1.6, 2, 3, INK, cy=body_r * 1.1)
    v.box((-1, 1), (rnd(body_r * 2), length - 4), (0, 2), neck)
    v.box((-1, 2), (length - 4, length), (0, 2) if not viol else (0, 3), neck)
    for x in (-1, 0):
        v.box((x, x + 1), (2, length - 4), (2, 3), STRING)
    return v, (0, rnd(body_r * 2) + 3, 0), (0, 1, 0), (0, 0, 1)


def lyre(wood="#b07038"):
    v = grid()
    v.box((-5, 5), (0, 3), (-1, 1), wood)
    for s in (-1, 1):
        for y in range(3, 16):
            x = s * (4 + rnd(1.5 * math.sin(y / 15 * math.pi)))
            v.set(x, y, 0, wood)
            v.set(x, y, -1, wood)
    v.box((-6, 6), (15, 16), (-1, 1), WOOD_DARK)
    for x in range(-3, 4, 2):
        v.box((x, x + 1), (3, 15), (0, 1), STRING)
    return v, (0, 2, 0), (0, 1, 0), (0, 0, 1)


def flute(wood="#c8a060", length=28, holes=INK, bell_r=None):
    v = grid()
    tube(v, (lambda y: 1.2 + max(0, y - length + 6) * .45) if bell_r else 1.2, 0, length, wood)
    for y in range(6, length - 8, 3):
        v.set(0, y, 1, holes)
    return long(v, 8, (0, 0, 1))


def pan_flute(wood="#c8a060", tie="#7a3a2a"):
    v = grid()
    for k in range(6):
        v.box((k * 2 - 6, k * 2 - 5), (0, 16 - k * 2), (0, 2), wood)
        v.set(k * 2 - 6, 15 - k * 2, 2, INK)
    v.box((-6, 6), (3, 4), (2, 3), tie)
    return v, (0, 4, 0), (0, 1, 0), (0, 0, 1)


def horn(color="#d8c8a0", rim=BRASS, length=22, curl=3.0):
    """A horn along a curve: its mouthpiece at the bottom, its bell at the top."""
    v = grid()
    for y in range(length):
        t = y / (length - 1)
        x = curl * math.sin(t * math.pi * .7)
        r = .9 + t * t * 3
        for xx in range(math.floor(x - r), math.ceil(x + r) + 1):
            for z in range(math.floor(-r), math.ceil(r) + 1):
                if math.hypot(xx + .5 - x, z + .5) <= r:
                    v.set(xx, y, z, rim if y >= length - 2 or y < 2 else color)
    return long(v, 6, (1, 0, 0))


def bagpipes(bag="#7a3a5a", pipe=WOOD_DARK):
    v = grid()
    ball(v, (0, 6, 0), 6, bag, ry=5, rz=3.5)
    for x, top in ((-3, 20), (0, 17), (3, 15)):
        tube(v, 1, 9, top, pipe, cx=x)
        tube(v, 1.6, top - 1, top, BRASS, cx=x)
    for y in range(-6, 2):
        v.set(4, y, 0, pipe)
    return long(v, 6, (0, 0, 1))


def dulcimer(wood="#a0683a"):
    v = grid()
    for y in range(0, 18):
        w = rnd(4 + y * .25)
        v.box((-w, w), (y, y + 1), (0, 3), wood)
    disc(v, 2, 3, 4, INK, cy=9)
    for x in range(-4, 5, 2):
        v.box((x, x + 1), (1, 17), (3, 4), STRING)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


# Herbs, seeds, materials ---------------------------------------------------------------------

def herb(leaf=GREEN_LEAF, flower=None, tie="#c8b48a", stems=6, length=14):
    """A bunch of herbs along Y, tied at the stems; flowers at the top."""
    v = grid()
    for k in range(stems):
        a = (k - stems / 2) * .25
        for y in range(0, length):
            x = rnd(math.sin(a) * y * .6)
            v.set(x, y, k % 2, GREEN_DARK if y < 4 else leaf)
            if y > 4 and y % 3 == k % 3:
                v.set(x + (1 if a > 0 else -1), y, k % 2, leaf)
        if flower:
            ball(v, (rnd(math.sin(a) * length * .6), length, k % 2), 1.2, flower)
    v.box((-1, 2), (2, 4), (-1, 2), tie)
    return long(v, 3, (1, 0, 0))


def leaf_of(color=GREEN_LEAF, vein=GREEN_DARK, length=14):
    v = grid()
    for y in range(0, length):
        w = rnd(4 * math.sin(math.pi * y / length))
        v.box((-w, w + 1), (y, y + 1), (0, 1), color)
    v.box((0, 1), (-2, length), (1, 2), vein)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def flower(petal="#b8c8f0", heart="#f0e070", stem=GREEN_DARK, length=14):
    v = grid()
    v.box((0, 1), (0, length - 3), (0, 1), stem)
    v.set(1, 5, 0, GREEN_LEAF)
    v.set(2, 6, 0, GREEN_LEAF)
    for k in range(6):
        a = k * math.pi / 3
        ball(v, (2 * math.cos(a) + .5, length + 2 * math.sin(a), .5), 1.4, petal, rz=.8)
    v.set(0, length, 1, heart)
    return long(v, 3, (0, 0, 1))


def mushroom(cap="#c8302a", spots="#f0e8d8", stem_c="#efe6d0"):
    v = grid()
    tube(v, 1.6, 0, 5, stem_c)
    ball(v, (0, 5, 0), 4.5, lambda x, y, z: spots if (x * 3 + z * 5 + y) % 7 == 0 else cap, ry=3.5, keep=lambda x, y, z: y >= 5)
    return standing(v, 9)


def lump(rock=STONE, vein=None, r=4.5, shine=None):
    """A lump of ore or coal: a rough rock with veins."""
    v = grid()
    def c(x, y, z):
        if vein and (x * 5 + y * 3 + z * 7) % 6 == 0:
            return vein
        if shine and (x + y * 2 + z) % 9 == 0:
            return shine
        return rock if (x + y + z) % 4 else shade(rock, .85)
    ball(v, (0, r * .7, 0), r, c, ry=r * .75, rz=r * .85, keep=lambda x, y, z: (x * 7 + y * 11 + z * 13) % 17 != 0 or y < 2)
    return standing(v, rnd(r * 1.4))


def ingot(metal, length=12):
    v = grid()
    for y in range(0, 4):
        v.box((-length // 2 + y // 2, length // 2 - y // 2), (y, y + 1), (-3 + y // 2, 3 - y // 2), metal if y < 3 else shade(metal, 1.2))
    return standing(v, 4)


def log_of(bark="#6e4a2a", wood_c="#d8b078", length=30, r=4.5):
    v = grid()
    tube(v, r, 0, length, lambda x, y, z: (wood_c if y in (0, length - 1) and math.hypot(x + .5, z + .5) < r - 1 else (shade(bark, .8) if (x + y) % 5 == 0 else bark)))
    return long(v, length // 2, (0, 0, 1))


def plank(wood_c="#c89a5a", length=32):
    v = grid()
    for x in range(-4, 4):
        for y in range(0, length):
            for z in range(0, 2):
                v.set(x, y, z, shade(wood_c, .82) if (x == -2 and y % 9 < 5) or y in (0, length - 1) else wood_c)
    return v, (0, length // 2, 0), (0, 1, 0), (0, 0, 1)


def pelt(fur="#8a8a8a", length=24):
    """An animal's pelt lying flat: body, legs, a tail."""
    v = grid()
    for y in range(0, length):
        t = y / length
        w = rnd(5 + 2 * math.sin(math.pi * t))
        for x in range(-w, w):
            v.set(x, y, 0, shade(fur, .8 + ((x * 7 + y * 3) % 5) * .08))
    for lx, ly in ((-1, 3), (1, 3), (-1, length - 5), (1, length - 5)):
        for k in range(4):
            v.set(lx * (6 + k), ly + k * (1 if ly > 5 else -1) // 2, 0, fur)
    for y in range(-6, 0):
        v.set(0, y, 0, fur)
        v.set(1, y, 0, fur)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def seed_packet(paper="#d8c8a0", picture="#e0a030", seeds=None):
    v = grid()
    v.box((-4, 4), (0, 10), (0, 2), paper)
    v.box((-4, 4), (9, 10), (0, 2), shade(paper, .8))
    ball(v, (0, 5, 2), 2.2, picture, ry=2.2, rz=.8)
    if seeds:
        for x in (-2, 0, 2):
            v.set(x, 1, 2, seeds)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


# Magic oddments ------------------------------------------------------------------------------

def statuette(material, kind="quadruped", base=None):
    """A small figurine on a plinth standing: a four-legged beast, a bird, a winged beast, an
    insect, a big beast with a trunk."""
    v = grid()
    v.box((-4, 4), (0, 2), (-3, 3), base or shade(material, .7))
    hi = shade(material, 1.25)
    if kind in ("quadruped", "griffon", "elephant", "horse", "lion", "goat", "dog"):
        big = kind == "elephant"
        ball(v, (0, 6 if big else 5, 0), 3.8 if big else 3.2, material, ry=2.4, rz=2)
        for x, z in ((-2, -1), (2, -1), (-2, 1), (2, 1)):
            v.box((x, x + 1), (2, 4), (z, z + 1), material)
        hx = 4 if kind != "dog" else 3
        ball(v, (hx, 8 if kind in ("horse", "goat", "lion", "griffon") else 7, 0), 1.8, hi if kind == "lion" else material)
        if kind == "elephant":
            for y in range(3, 7):
                v.set(hx + 2, y, 0, material)
        if kind == "goat":
            v.set(hx, 10, -1, hi)
            v.set(hx, 10, 1, hi)
        if kind == "griffon":
            for y in range(6, 10):
                v.box((-2, 1), (y, y + 1), (-3 - (y - 6) // 2, -2), hi)
                v.box((-2, 1), (y, y + 1), (2, 3 + (y - 6) // 2), hi)
        if kind == "lion":
            ball(v, (hx - .5, 8, 0), 2.4, hi)
        v.set(-4, 6, 0, material)
        v.set(-5, 7, 0, material)
    elif kind in ("bird", "owl", "raven"):
        ball(v, (0, 6, 0), 2.6, material, ry=3.6)
        ball(v, (0, 10.5, .5), 1.8, material)
        v.set(0, 10, 2, hi)
        if kind == "owl":
            v.set(-1, 11, 2, hi)
            v.set(1, 11, 2, hi)
            v.set(-1, 12, 0, material)
            v.set(1, 12, 0, material)
    else:  # insect
        ball(v, (0, 4, 0), 2.4, material, ry=1.6, rz=3)
        for s in (-1, 1):
            for k in range(4):
                v.set(s * (2 + k), 5 + k // 2, 0, hi)
    return standing(v, 12)


def feather(color="#efe8d8", quill_c=None, length=16):
    v = grid()
    v.box((0, 1), (0, length), (0, 1), quill_c or shade(color, .7))
    for y in range(3, length):
        w = rnd(2.6 * math.sin(math.pi * (y - 3) / (length - 3)))
        v.box((-w, 0), (y, y + 1), (0, 1), color)
        v.box((1, 1 + w), (y, y + 1), (0, 1), shade(color, .9))
    return v, (0, 2, 0), (0, 1, 0), (0, 0, 1)


def horseshoes(metal=IRON, glow=None):
    v = grid()
    for cx in (-5, 5):
        for k in range(18):
            a = math.pi * 1.25 * k / 17 - math.pi * .125
            v.set(rnd(cx + 3.4 * math.cos(a)), rnd(4 + 4 * math.sin(a)), 0, glow if glow and k % 4 == 0 else metal)
            v.set(rnd(cx + 2.6 * math.cos(a)), rnd(4 + 3.2 * math.sin(a)), 0, metal)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def carpet(main="#8a2a3a", border="#d8b048", length=30, r=3.5):
    """A rolled carpet along Y, its pattern at the ends."""
    v = grid()
    tube(v, r, 0, length, lambda x, y, z: border if y < 2 or y >= length - 2 else (shade(main, .8) if (y // 3) % 2 else main))
    tube(v, 1.4, 0, length, shade(main, .6))
    return long(v, length // 2, (0, 0, 1))


def orb(glass="#a8c8e8", stand=BRASS, r=4.5, inner=None):
    """A crystal ball (an orb) on its stand."""
    v = grid()
    tube(v, 3.5, 0, 2, stand)
    ball(v, (0, 2 + r, 0), r, lambda x, y, z: inner if inner and math.hypot(x + .5, y - 2 - r + .5, z + .5) < r * .45 else glass)
    v.set(-2, rnd(3 + r * 1.3), 3, "#ffffff")
    return standing(v, rnd(2 + 2 * r))


def cube(color, edge=None, size=8, marks=None):
    v = grid()
    n = size // 2
    for x in range(-n, n):
        for y in range(0, size):
            for z in range(-n, n):
                on_edge = sum((x in (-n, n - 1), y in (0, size - 1), z in (-n, n - 1))) >= 2
                v.set(x, y, z, (edge or shade(color, .7)) if on_edge else (marks if marks and (x + y + z) % 4 == 0 else color))
    return standing(v, size)


def fan(color="#e8d0a0", rib=WOOD_DARK):
    v = grid()
    for k in range(9):
        a = math.pi * (.15 + .7 * k / 8)
        for t in range(0, 14):
            v.set(rnd(t * math.cos(a)), rnd(t * math.sin(a)), 0, rib if t < 4 or k % 2 == 0 and t < 13 else color)
            v.set(rnd(t * math.cos(a) + .5), rnd(t * math.sin(a)), 0, color if t >= 4 else rib)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def wings_folded(feather_c="#efe8d8"):
    v = grid()
    for s in (-1, 1):
        for y in range(0, 16):
            w = rnd(4 * math.sin(math.pi * min(1, (y + 2) / 16)))
            for k in range(w):
                v.set(s * (1 + k), y, 0, shade(feather_c, .8 + (y % 3) * .1))
    v.box((-1, 1), (12, 15), (0, 2), LEATHER_DARK)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def bands(metal=IRON):
    v = grid()
    for y0 in (0, 4, 8):
        tube(v, 4.5, y0, y0 + 2, metal, inner=3.4)
    v.box((-1, 1), (0, 10), (4, 5), shade(metal, .7))
    return standing(v, 10)


def bowl_of(metal, water=None, height=4):
    v = grid()
    tube(v, lambda y: 3 + y * 1.1, 0, height, metal, inner=0)
    tube(v, 3 + height * 1.1 - 1, 1, height, water or shade(metal, .7))
    return standing(v, height)


def brazier(metal=IRON, coals="#d85a2a"):
    v = grid()
    for x, z in ((-3, -3), (2, -3), (0, 3)):
        v.box((x, x + 1), (0, 5), (z, z + 1), metal)
    tube(v, lambda y: 4 + (y - 5) * .8, 5, 9, metal, inner=0)
    tube(v, 5, 8, 9, coals)
    ball(v, (0, 10, 0), 1.6, FLAME, ry=2)
    return standing(v, 11)


def chime(metal=SILVER):
    """A chime: a hollow tube and the rod that strikes it, lying side by side."""
    v = grid()
    tube(v, 1.4, 0, 18, metal, inner=.5)
    v.box((4, 5), (0, 14), (0, 1), WOOD_DARK)
    ball(v, (4.5, 15, .5), 1.4, BRASS)
    return long(v, 9, (1, 0, 0))


def hole_cloth(color="#141018", rim="#3a3048"):
    """A portable hole (and the like) folded: a dark round cloth lying flat."""
    v = grid()
    disc(v, 7, 0, 1, rim, cy=7)
    disc(v, 6, 1, 2, color, cy=7)
    for x in range(-6, 7):
        v.set(x, 7, 2, rim)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def sphere_of(color="#08060c", glint="#3a2a5a", r=6):
    v = grid()
    ball(v, (0, r, 0), r, lambda x, y, z: glint if (x + y * 2 + z) % 11 == 0 else color)
    return standing(v, 2 * r)


def tonic(color, pot="#6a8a5a", lid="#3a2a1a"):
    """A small pot of salve or ointment: low and wide, a lid."""
    v = grid()
    tube(v, 3.6, 0, 4, pot)
    tube(v, 3.2, 3, 4, color)
    tube(v, 3.8, 4, 5, lid)
    return standing(v, 5)


# More weapons --------------------------------------------------------------------------------

def dagger(length=24, blade=METAL, guard=METAL_DARK, handle=LEATHER_DARK, curved=0.0):
    v = grid()
    v.box((-1, 1), (0, 2), (-1, 1), guard)
    rod(v, 2, 7, handle)
    v.box((-3, 3), (7, 8), (-1, 1), guard)
    for y in range(8, length):
        left = length - y
        half = min(2, left * .5 + .5)
        off = rnd(curved * ((y - 8) / (length - 8)) ** 2)
        for x in range(-rnd(half), rnd(half + .01)):
            v.set(x + off, y, 0, blade)
            v.set(x + off, y, -1, blade)
    return v, (0, 4, 0), (0, 1, 0), (1, 0, 0)


def blade(length, width=4, curve=0.0, guard=METAL_DARK, handle=LEATHER_DARK, cup=False, metal=METAL, grip=10):
    """A sword's blade of any shape: straight (width), curved (scimitar), thin with a cup hilt
    (rapier)."""
    v = grid()
    v.box((-1, 2), (0, 3), (-1, 1), guard)
    rod(v, 3, grip, handle)
    if cup:
        ball(v, (0, grip + 1, 0), 3.5, guard, ry=1.6, keep=lambda x, y, z: y <= grip + 1)
    else:
        v.box((-5, 5), (grip, grip + 2), (-1, 1), guard)
    for y in range(grip + 2, length):
        left = length - y
        half = min(width, left + 1) / 2
        off = rnd(curve * ((y - grip) / (length - grip)) ** 2)
        for x in range(-rnd(half), rnd(half + .01)):
            v.set(x + off, y, -1, metal)
            if width >= 3:
                v.set(x + off, y, 0, metal)
    return v, (0, grip // 2 + 2, 0), (0, 1, 0), (1, 0, 0)


def club(length=36, wood=WOOD, head_r=3.2, spikes=None, band=None):
    v = grid()
    tube(v, lambda y: 1.2 + (y / length) ** 1.6 * head_r, 0, length, lambda x, y, z: band if band and y in (length - 9, length - 8) else wood)
    if spikes:
        for k in range(10):
            a = k * 2.4
            y = length - 3 - (k % 4) * 2
            r = 1.2 + (y / length) ** 1.6 * head_r + 1
            v.set(rnd(r * math.cos(a)), y, rnd(r * math.sin(a)), spikes)
    rod(v, 0, 6, LEATHER_DARK, 3)
    return v, (0, 4, 0), (0, 1, 0), (1, 0, 0)


def mace(length=34, metal=METAL_DARK, head=METAL, kind="flanged"):
    """A mace (flanged head), a morningstar (a spiked ball), a flail (a ball on a chain)."""
    v = grid()
    rod(v, 0, length - 8 if kind != "flail" else length - 14, WOOD if kind != "flanged" else metal)
    rod(v, 0, 6, LEATHER_DARK, 3)
    top = length - 4
    if kind == "flanged":
        for k in range(6):
            a = k * math.pi / 3
            for y in range(length - 9, length - 1):
                for t in range(1, 4):
                    v.set(rnd(t * math.cos(a)), y, rnd(t * math.sin(a)), head)
        tube(v, 1.5, length - 1, length, metal)
    elif kind == "morningstar":
        ball(v, (0, top, 0), 3.4, head)
        for d in ((4, 0, 0), (-4, 0, 0), (0, 4, 0), (0, 0, 4), (0, 0, -4), (3, 3, 0), (-3, 3, 0), (0, 3, 3), (0, 3, -3)):
            v.set(d[0], top + d[1], d[2], METAL_DARK)
    else:  # flail: a chain from the handle's top, a spiked ball at its end
        for k in range(6):
            v.set(k % 2, length - 14 + k, 0, METAL_DARK)
        ball(v, (1, length - 4, 0), 3, head)
        for d in ((4, 0, 0), (-3, 0, 0), (0, 3, 0), (0, 0, 3), (0, 0, -3)):
            v.set(1 + d[0], length - 4 + d[1], d[2], METAL_DARK)
    return v, (0, 4, 0), (0, 1, 0), (1, 0, 0)


# Where the long weapons are held (voxels from the butt, 2026-12-09): near the middle of the shaft, so
# upright at rest with the fist at the hip the butt stands on the ground. Others: 0.3 of the length.
POLEARM_GRIPS = {"glaive": 46, "halberd": 46, "lance": 53, "pike": 49}


def polearm(length=96, kind="glaive", wood=WOOD, metal=METAL):
    """A shaft with a head: glaive (a long curved blade), halberd (an axe blade and a spike),
    pike (a small point on a very long shaft), lance (a cone with a guard), trident."""
    grip = POLEARM_GRIPS.get(kind, rnd(length * .3))
    v = grid()
    top = length - (16 if kind in ("glaive", "halberd") else 10)
    if kind == "lance":
        tube(v, lambda y: 1.2 + max(0, (y - length * .3) / length) * 2.5 if y < length * .4 else max(.8, 3.2 * (length - y) / (length * .6)), 0, length, lambda x, y, z: (shade(wood, .8) if y % 8 < 4 else wood) if y > length * .3 else LEATHER_DARK)
        tube(v, 4.5, rnd(length * .3), rnd(length * .3) + 2, METAL_DARK)
        return v, (0, grip, 0), (0, 1, 0), (1, 0, 0)
    rod(v, 0, top + 2, wood)
    if kind == "glaive":
        for y in range(top, length):
            t = (y - top) / (length - top)
            w = rnd(3 * math.sin(math.pi * min(1, t * 1.2 + .1)))
            for x in range(0, w + 1):
                v.set(x + rnd(t * t * 3), y, 0, metal)
                v.set(x + rnd(t * t * 3), y, -1, metal)
    elif kind == "halberd":
        for x in range(1, 9):
            half = 3 + x * .4
            for y in range(rnd(top + 6 - half), rnd(top + 6 + half)):
                v.set(x, y, 0, metal)
                v.set(x, y, -1, metal)
        for x in range(-4, 0):
            v.set(x, top + 6, 0, metal)
        for y in range(top + 2, length):
            v.set(0, y, 0, metal)
            v.set(0, y, -1, metal)
    elif kind == "pike":
        for y in range(top, length):
            half = max(0, 2 * (length - y) / (length - top))
            for x in range(-rnd(half), rnd(half) + 1):
                v.set(x, y, 0, metal)
    elif kind == "trident":
        v.box((-5, 6), (top, top + 2), (-1, 1), metal)
        for x in (-5, 0, 5):
            for y in range(top, length - (2 if x else 0)):
                v.set(x, y, 0, metal)
                v.set(x, y, -1, metal)
            v.set(x + (1 if x <= 0 else -1), length - (4 if x else 2), 0, metal)
    return v, (0, grip, 0), (0, 1, 0), (1, 0, 0)


def axe_of(length=52, double=False, metal=METAL, wood=WOOD, small=False):
    """The kit's axe, larger with a second blade (a greataxe), smaller (a handaxe)."""
    v = grid()
    rod(v, 0, length, wood)
    rod(v, 4, 12, LEATHER_DARK)
    top = length - 3
    reach = 7 if small else 10
    for side in ((1, -1) if double else (1,)):
        for x in range(1, reach):
            half = 2 + x * (.6 if small else .75)
            for y in range(rnd(top - 6 - half), rnd(top - 6 + half)):
                c = metal if x < reach - 2 else "#d5dce6"
                v.set(side * x - (side < 0), y, -1, c)
                v.set(side * x - (side < 0), y, 0, c)
    v.box((-2, 2), (top - 9, top - 3), (-1, 1), METAL_DARK)
    return v, (0, 8, 0), (0, 1, 0), (1, 0, 0)


def hammer_of(length=40, head=METAL_DARK, face=METAL, w=6, pick=False, h=8):
    """The kit's hammer with another head: a warhammer, a maul (big), a war pick (a spike)."""
    v = grid()
    rod(v, 0, length, WOOD)
    v.box((-w, w + 1 if not pick else 3), (length - h - 1, length - 1), (-3, 3), head)
    if not pick:
        v.box((w, w + 1), (length - h - 1, length - 1), (-3, 3), face)
        v.box((-w, -w + 1), (length - h - 1, length - 1), (-3, 3), face)
    else:
        for x in range(3, 12):
            yy = length - h // 2 - 1 - (x - 3) // 3
            v.box((x, x + 1), (yy - 1, yy + 1), (-1, 1), face)
    return v, (0, 8, 0), (0, 1, 0), (1, 0, 0)


def sickle(blade_c=METAL, handle=WOOD):
    v = grid()
    rod(v, 0, 10, handle)
    for k in range(26):
        a = math.pi * .9 * k / 25
        r = 7 + (1 if k < 20 else 0)
        x, y = rnd(-r * math.cos(a) + r), rnd(10 + r * math.sin(a))
        v.set(x - 7 + 7, y, 0, blade_c)
        v.set(x - 7 + 7, y, -1, blade_c)
        if k < 22:
            v.set(x - 7 + 7 + (1 if k < 12 else 0), y - (1 if k >= 12 else 0), 0, blade_c)
    return v, (0, 5, 0), (0, 1, 0), (1, 0, 0)


def whip(leather="#5e3e24", handle=LEATHER_DARK):
    """A coiled whip lying flat, its handle out."""
    v = grid()
    for k in range(120):
        a = 2 * math.pi * k / 60
        r = 6 - k / 40
        v.set(rnd(r * math.cos(a)), rnd(8 + r * math.sin(a)), (k // 60), leather)
    v.box((5, 7), (0, 8), (0, 2), handle)
    return v, (6, 2, 0), (0, 1, 0), (0, 0, 1)


def sling(leather=LEATHER, cord="#c8b48a"):
    v = grid()
    ball(v, (0, 10, 0), 2.5, leather, ry=1.6, rz=1)
    for s in (-1, 1):
        for y in range(0, 10):
            v.set(s * rnd(2.6 - y * .2), 10 - y if s < 0 else 9 - y, 0, cord)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def blowgun(wood="#8a6a3a", length=36):
    v = grid()
    tube(v, 1.3, 0, length, lambda x, y, z: LEATHER_DARK if y in (4, 5, length - 6) else wood)
    return long(v, 6, (0, 0, 1))


def net(cord="#c8b48a", weight=METAL_DARK):
    """A folded net lying flat: a mesh of cord, weights at its corners."""
    v = grid()
    for x in range(-7, 7):
        for y in range(0, 12):
            if x % 3 == 0 or y % 3 == 0:
                v.set(x, y, 0, cord)
    for x, y in ((-7, 0), (6, 0), (-7, 11), (6, 11)):
        v.box((x, x + 1), (y, y + 1), (0, 2), weight)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def javelin(length=56, wood=WOOD, metal=METAL):
    v = grid()
    rod(v, 0, length - 6, wood)
    rod(v, rnd(length * .45), rnd(length * .45) + 4, LEATHER_DARK)
    for y in range(length - 6, length):
        half = (length - y) / 3
        for x in range(-rnd(half), rnd(half) + 1):
            v.set(x, y, 0, metal)
            v.set(x, y, -1, metal)
    return v, (0, rnd(length * .45) + 2, 0), (0, 1, 0), (1, 0, 0)


def darts(metal=METAL, fletch="#b0302a", count=3):
    v = grid()
    for k in range(count):
        x = k * 3 - 3
        v.box((x, x + 1), (4, 14), (0, 1), WOOD)
        v.box((x, x + 1), (14, 17), (0, 1), metal)
        v.box((x - 1, x + 2), (0, 4), (0, 1), fletch)
    return long(v, 8)


def hand_crossbow(scale=0.6, wood=WOOD, metal=METAL_DARK):
    v, grip, axis, front = crossbow(rnd(48 * scale))
    if scale < .7:
        # (The kit's crossbow at a smaller size: its prod cut to fit.)
        for (x, y, z) in list(v.cells):
            if abs(x) > 9:
                del v.cells[(x, y, z)]
    # (Held at the middle of its stock, as the larger ones: 10 voxels from the butt.)
    return v, (0, 10, 0), axis, front


def firearm(length, stock, grip, butt=8, wood=WOOD, metal=IRON):
    """A musket or a pistol (SRD 5.2.1's firearms): a wooden stock from the butt, an iron barrel along
    it to the muzzle, the lock and its hammer at the side above the fist; held at `grip` voxels from
    the butt, the muzzle ahead (as the crossbows, front +X: the lock's side)."""
    v = grid()
    v.box((-2, 2), (0, stock), (-1, 2), wood)
    v.box((-3, 3), (0, butt), (-1, 2), WOOD_DARK)                       # the butt, wider
    tube(v, 1.2, stock - 6, length, lambda x, y, z: METAL_DARK if y >= length - 2 else metal, cx=.5, cz=.5)
    for y in range(stock - 6, stock, 3):                                # bands holding the barrel
        v.box((-2, 3), (y, y + 1), (-1, 2), BRASS)
    v.box((2, 4), (grip + 2, grip + 6), (0, 1), METAL_DARK)             # the lock
    v.box((3, 5), (grip + 5, grip + 7), (0, 1), METAL)                  # its hammer
    v.box((-1, 1), (grip - 3, grip - 1), (2, 3), METAL_DARK)            # the trigger guard
    return v, (0, grip, 0), (0, 1, 0), (1, 0, 0)


def pots(colors=("#c8302a", "#3a6ad8", "#e8c040"), box=WOOD):
    """Little pots of paint in a box (marvelous pigments)."""
    v = grid()
    v.box((-6, 6), (0, 3), (-3, 3), box)
    for k, c in enumerate(colors):
        tube(v, 1.6, 3, 6, CLAY, cx=-4 + k * 4 + .5, cz=.5)
        tube(v, 1.2, 5, 6, c, cx=-4 + k * 4 + .5, cz=.5)
    return standing(v, 6)


def mortar(stone="#a8a49a", pestle="#7a766e"):
    v = grid()
    tube(v, lambda y: 3 + y * .5, 0, 5, stone)
    tube(v, 4.6, 4, 5, shade(stone, .7), inner=0)
    for k in range(9):
        v.set(1 + k // 3, 4 + k, 0, pestle)
        v.set(2 + k // 3, 4 + k, 0, pestle)
    return standing(v, 5)


def tongs(metal=METAL_DARK, length=30):
    v = grid()
    for s in (-1, 1):
        for y in range(0, length):
            x = s * (1 if y < length * .6 else 1 + rnd((y - length * .6) * .25))
            v.set(x, y, 0, metal)
            v.set(x, y, -1, metal)
    v.box((-2, 3), (rnd(length * .6) - 1, rnd(length * .6) + 1), (-1, 1), METAL)
    return long(v, 8)


def bandage(linen="#f0ece0"):
    v = grid()
    tube(v, 3, 0, 7, lambda x, y, z: shade(linen, .86) if math.hypot(x + .5, z + .5) < 2 else linen)
    for k in range(8):
        v.set(3, 1 + k, 2 + k // 4, linen)
    return standing(v, 7)


def boot_one(leather="#5e3e24", sole="#3a2a1a", worn=True):
    v = grid()
    v.box((-2, 2), (0, 1), (-3, 6), sole)
    v.box((-2, 2), (1, 3), (-3, 6), leather)
    for y in range(3, 10):
        for x in range(-2, 2):
            for z in range(-3, 1):
                v.set(x, y, z, shade(leather, .8) if worn and (x + y) % 5 == 0 else leather)
    v.set(0, 2, 6, INK)
    return standing(v, 10)


def saddlebags(leather="#7a4a2a", strap=LEATHER_DARK):
    v = grid()
    for cx in (-6, 6):
        v.box((cx - 4, cx + 4), (0, 9), (-2, 3), leather)
        v.box((cx - 4, cx + 4), (6, 9), (3, 4), shade(leather, .8))
        v.set(cx, 6, 4, BRASS)
    v.box((-6, 6), (8, 10), (-1, 2), strap)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def bridle(leather=LEATHER_DARK, bit=METAL):
    v = grid()
    for k in range(80):
        a = 2 * math.pi * k / 40
        r = 6 - k / 30
        v.set(rnd(r * math.cos(a)), rnd(6 + r * math.sin(a)), k // 40, leather)
    v.box((-4, 5), (5, 6), (2, 3), bit)
    for x in (-4, 4):
        disc(v, 1.6, 2, 3, bit, cx=x + .5, cy=5.5, inner=.6)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def flower_pot(pot=CLAY, bloom=("#e05a7a", "#f0d040")):
    v = grid()
    tube(v, lambda y: 3.2 + y * .2, 0, 7, pot)
    tube(v, 4.8, 6, 7, shade(pot, .8))
    for k in range(5):
        x, z = rnd(2 * math.cos(k * 1.3)), rnd(2 * math.sin(k * 1.3))
        for y in range(7, 11 + k % 3):
            v.set(x, y, z, GREEN_DARK)
        ball(v, (x + .5, 12 + k % 3, z + .5), 1.3, bloom[k % len(bloom)])
    return standing(v, 14)


def big_mirror(frame=TRIM, glass="#c8d8e4"):
    v = grid()
    v.box((-6, 6), (0, 20), (0, 1), frame)
    v.box((-5, 5), (1, 19), (1, 2), glass)
    v.box((-3, 3), (19, 21), (0, 1), frame)
    return v, (0, 0, 0), (0, 1, 0), (0, 0, 1)


def backpack_of(color, flap, roll=None, trim=None, height=24, width=14, depth=7):
    return backpack(height, width, depth, color, flap, roll=roll, trim=trim)


# Mounts, vehicles and ships: bought, not carried; their models give their icons (and a toy-like
# look should one be dropped). Built along X, standing (+Y up), their side to the front (+Z).

def animal(coat, kind="horse", mane=None, hooves="#3a2a1a", size=1.0, blanket=None):
    """A beast of burden or a hound standing: a horse (riding, draft, war, pony), a donkey or
    mule (long ears), a camel (a hump, a long neck), an elephant (a trunk, big ears), a mastiff."""
    v = grid()
    k = size
    dark = shade(coat, .75)
    if kind == "elephant":
        ball(v, (0, 13 * k, 0), 9 * k, coat, ry=7 * k, rz=6 * k)
        for x in (-5, 5):
            for z in (-3, 3):
                tube(v, 2.2 * k, 0, rnd(9 * k), coat, cx=x * k, cz=z * k)
        ball(v, (11 * k, 15 * k, 0), 4.5 * k, coat)
        for y in range(rnd(3 * k), rnd(14 * k)):
            v.set(rnd(14 * k + (14 * k - y) * .15), y, 0, dark)
            v.set(rnd(14 * k + (14 * k - y) * .15), y, -1, dark)
        ball(v, (9 * k, 16 * k, 4.5 * k), 3.5 * k, dark, rz=1)
        ball(v, (9 * k, 16 * k, -4.5 * k), 3.5 * k, dark, rz=1)
        v.set(rnd(13 * k), rnd(12 * k), 2, "#f0ecd8")
        return standing(v, rnd(22 * k))
    if kind == "mastiff":
        ball(v, (0, 7 * k, 0), 6 * k, coat, ry=3.2 * k, rz=3 * k)
        for x in (-4, 4):
            for z in (-2, 1):
                v.box((rnd(x * k), rnd(x * k) + 2), (0, rnd(6 * k)), (z, z + 2), coat)
        ball(v, (7 * k, 10 * k, 0), 3 * k, coat, ry=2.6 * k)
        v.box((rnd(9 * k), rnd(11 * k)), (rnd(8 * k), rnd(10 * k)), (-1, 1), dark)
        for z in (-2, 1):
            v.box((rnd(6 * k), rnd(7 * k)), (rnd(12 * k), rnd(13 * k)), (z, z + 1), dark)
        for y in range(rnd(7 * k), rnd(10 * k)):
            v.set(-rnd(6 * k) - (y - rnd(7 * k)), y, 0, coat)
        return standing(v, rnd(13 * k))
    long_neck = kind == "camel"
    ball(v, (0, 12 * k, 0), 8 * k, coat, ry=4 * k, rz=3.6 * k)
    if kind == "camel":
        ball(v, (-1 * k, 16 * k, 0), 3.5 * k, coat, ry=3 * k, rz=2.6 * k)
    for x in (-6, 6):
        for z in (-2, 1):
            v.box((rnd(x * k) - 1, rnd(x * k) + 1), (0, rnd(10 * k)), (z, z + 2), coat)
            v.box((rnd(x * k) - 1, rnd(x * k) + 1), (0, 1), (z, z + 2), hooves)
    nx, ny = (9 * k, 18 * k) if not long_neck else (10 * k, 21 * k)
    for t in range(9):
        a = t / 8
        ball(v, (rnd(6 * k + a * (nx - 6 * k)), rnd(13 * k + a * (ny - 13 * k)), 0), 2.2 * k, coat)
    ball(v, (nx + 2 * k, ny - 1 * k, 0), 2.6 * k, coat, ry=1.8 * k, rz=1.8 * k)
    v.set(rnd(nx + 4 * k), rnd(ny - 1 * k), 0, dark)
    ears = 4 if kind in ("donkey", "mule") else 2
    for z in (-1, 1):
        for y in range(ears):
            v.set(rnd(nx), rnd(ny + 1 * k) + y, z, dark)
    if mane:
        for t in range(12):
            a = t / 11
            v.set(rnd(5 * k + a * (nx - 5 * k)) - 1, rnd(14 * k + a * (ny - 14 * k)) + 2, 0, mane)
        for y in range(rnd(6 * k), rnd(12 * k)):
            v.set(-rnd(8 * k) - (12 * k - y) // 3, y, 0, mane)
    if blanket:
        ball(v, (0, 13 * k, 0), 6 * k, blanket, ry=3.4 * k, rz=4.2 * k, keep=lambda x, y, z: y >= rnd(12 * k))
    return standing(v, rnd((ny + 2 * k)))


def wheel(v, cx, cy, z, r, wood=WOOD_DARK):
    disc(v, r, z, z + 1, wood, cx=cx, cy=cy, inner=r - 1.2)
    v.box((rnd(cx) - 1, rnd(cx) + 1), (rnd(cy) - 1, rnd(cy) + 1), (z, z + 1), wood)


def vehicle(kind="cart", wood=WOOD, cloth="#e8dcc0", trim=None):
    """A cart (two wheels, shafts), a wagon (four wheels, a cover), a carriage (a closed box with
    windows), a chariot (small, open behind), a sled (runners)."""
    v = grid()
    if kind == "sled":
        for z in (-4, 3):
            v.box((-10, 10), (0, 1), (z, z + 1), WOOD_DARK)
            v.set(10, 1, z, WOOD_DARK)
            v.set(11, 2, z, WOOD_DARK)
        for x in (-8, 7):
            v.box((x, x + 1), (1, 3), (-4, 4), WOOD_DARK)
        v.box((-10, 10), (3, 4), (-4, 4), wood)
        v.box((-10, -9), (4, 8), (-4, 4), wood)
        return standing(v, 8)
    w, h0 = {"cart": (8, 5), "wagon": (11, 6), "carriage": (10, 6), "chariot": (5, 5)}[kind]
    v.box((-w, w), (h0, h0 + 1), (-5, 5), shade(wood, .8))
    if kind == "carriage":
        v.box((-w + 1, w - 1), (h0 + 1, h0 + 10), (-5, 5), trim or "#5a2a2a")
        for x0 in (-w + 3, 2):
            v.box((x0, x0 + 4), (h0 + 5, h0 + 8), (5, 6), "#c8e0f0")
        v.box((-w, w), (h0 + 10, h0 + 11), (-5, 5), "#3a2a2a")
    elif kind == "chariot":
        v.box((-w, -w + 1), (h0 + 1, h0 + 6), (-5, 5), trim or BRONZE)
        v.box((-w, w), (h0 + 1, h0 + 4), (-5, -4), trim or BRONZE)
        v.box((-w, w), (h0 + 1, h0 + 4), (4, 5), trim or BRONZE)
    else:
        for z in (-5, 4):
            v.box((-w, w), (h0 + 1, h0 + 4), (z, z + 1), wood)
        for x in (-w, w - 1):
            v.box((x, x + 1), (h0 + 1, h0 + 4), (-5, 5), wood)
        if kind == "wagon":
            for x in range(-w + 1, w - 1):
                for z in range(-6, 6):
                    y = h0 + 4 + rnd(5 * math.sqrt(max(0, 1 - (z / 6) ** 2)))
                    v.set(x, y, z, cloth if x % 4 else shade(cloth, .85))
    wheels = (-w + 3, w - 3) if kind in ("wagon", "carriage") else (0,)
    r = 4 if kind != "chariot" else 4.5
    for x in wheels:
        for z in (-6, 5):
            wheel(v, x, r, z, r)
    if kind in ("cart", "chariot"):
        for z in (-3, 2):
            v.box((w, w + 9), (h0, h0 + 1), (z, z + 1), WOOD_DARK)
    return standing(v, h0 + 10)


def ship(kind="rowboat", hull="#8a5a2c", sail="#e8dcc0", stripe=None):
    """A boat or ship standing on its keel: a rowboat, a keelboat (a short mast), a longship (a
    striped square sail, shields along its side), a sailing ship and a warship (two masts, the
    warship castles), a galley (oars, one sail)."""
    v = grid()
    L = {"rowboat": 11, "keelboat": 14, "longship": 18, "sailing": 16, "galley": 19, "warship": 18}[kind]
    for x in range(-L, L):
        t = abs(x + .5) / L
        half = rnd(5 * math.sqrt(max(0, 1 - t ** 2.5)))
        depth = rnd(4 * (1 - t ** 3)) + 1
        for z in range(-half, half):
            for y in range(4 - depth, 5):
                inside = abs(z + .5) < half - 1 and y > 4 - depth + 1 and abs(x) < L - 2
                if not inside:
                    v.set(x, y, z, hull if y < 4 else shade(hull, .75))
    if kind == "longship":
        for x in (-L, L - 1):
            for y in range(4, 9):
                v.set(x + (y - 4) * (1 if x > 0 else -1) // 2, y, 0, hull)
        for x in range(-L + 4, L - 4, 3):
            disc(v, 1.2, 5, 6, ("#c83a2a", "#e8c040", "#2a5ab0")[(x // 3) % 3], cx=x + .5, cy=5)
    masts = {"rowboat": (), "keelboat": ((0, 10),), "longship": ((0, 14),), "sailing": ((-5, 16), (5, 18)), "galley": ((0, 13),), "warship": ((-5, 17), (5, 19))}[kind]
    for mx, mh in masts:
        v.box((mx, mx + 1), (4, 4 + mh), (0, 1), WOOD_DARK)
        top, bottom = 4 + mh - 1, 4 + mh // 3
        for y in range(bottom, top):
            hw = 3 + (top - y) // 3 if kind != "keelboat" else 2
            for x in range(mx - hw, mx + hw + 1):
                v.set(x, y, 1, (stripe if stripe and (x - mx) % 3 == 0 else sail))
    if kind == "galley":
        for x in range(-L + 4, L - 4, 3):
            for k in range(5):
                v.set(x - k // 2, 3 - k // 2, 5 + k, WOOD_DARK)
                v.set(x - k // 2, 3 - k // 2, -6 - k, WOOD_DARK)
    if kind == "warship":
        for x0 in (-L, L - 5):
            v.box((x0, x0 + 5), (5, 8), (-4, 4), shade(hull, .85))
    if kind == "rowboat":
        for x in (-4, 4):
            v.box((x, x + 1), (3, 4), (-4, 4), shade(hull, .8))
        for k in range(8):
            v.set(-2 + k, 5 + k // 3, 4 + k // 4, WOOD_DARK)
    return standing(v, 12)


def hay_bale(straw="#d6b25c", tie="#7a5a3a", shoe=IRON):
    """Stabling: a bale of hay, a horseshoe hung on it."""
    v = grid()
    for x in range(-7, 7):
        for y in range(0, 8):
            for z in range(-4, 4):
                v.set(x, y, z, tie if x in (-4, 3) else (shade(straw, .85) if (x + y * 3 + z) % 5 == 0 else straw))
    for k in range(14):
        a = math.pi * 1.25 * k / 13 - math.pi * .125
        v.set(rnd(3 * math.cos(a)), rnd(4 + 3 * math.sin(a)), 4, shoe)
    return standing(v, 8)


# The families' models: file (under models/, without .glb) -> (builder, hold style). Items name
# them in `items.py`. Hold styles: Grip (in the fist), Upright, Hang, Strap, Back.
FAMILY_GEAR = {}


def add(name, make, hold="Grip"):
    assert name not in FAMILY_GEAR and name not in GEAR, name
    FAMILY_GEAR[name] = (make, hold)


# Potions: healing reds, then one colour each; giant strength in long-necked flasks;
# resistances in square bottles; oils in flat flasks; poisons in cone vials.
for name, liquid, shape, stopper in (
        ("potion_healing", "#c8302a", "round", CORK), ("potion_healing_greater", "#d8304a", "round", SILVER), ("potion_healing_superior", "#e8306a", "round", GOLD),
        ("potion_healing_supreme", "#f03a8a", "bulb", GOLD), ("potion_swiftness", "#e8d040", "round", CORK), ("potion_antidote", "#6ab04a", "round", CORK),
        ("potion_animal_friendship", "#a87a4a", "round", CORK), ("potion_clairvoyance", "#8a6ad8", "round", CORK), ("potion_climbing", "#a08a6a", "round", SILVER),
        ("potion_diminution", "#d870c0", "round", CORK), ("potion_flying", "#d8f0f8", "round", SILVER), ("potion_gaseous_form", "#9a9aa8", "round", CORK),
        ("potion_growth", "#e89040", "round", GOLD), ("potion_heroism", "#3a6ad8", "round", GOLD), ("potion_invisibility", "#eef6fa", "round", SILVER),
        ("potion_mind_reading", "#c040a0", "round", SILVER), ("potion_poison", "#7a2a3a", "round", CORK), ("potion_speed", "#f0a020", "round", SILVER),
        ("potion_water_breathing", "#3a9ab0", "round", CORK),
        ("potion_giant_hill", "#8a6a3a", "bulb", CORK), ("potion_giant_frost", "#a8d8f0", "bulb", SILVER), ("potion_giant_stone", "#8a8a8a", "bulb", STONE_DARK),
        ("potion_giant_fire", "#e8602a", "bulb", BRASS), ("potion_giant_cloud", "#e8e8f8", "bulb", SILVER), ("potion_giant_storm", "#4a5aa8", "bulb", GOLD),
        ("philter_of_love", "#f080a0", "bulb", "#f0c0d0"),
        ("oil_etherealness", "#d8d8e8", "flat", SILVER), ("oil_sharpness", "#a8b0b8", "flat", IRON), ("oil_slipperiness", "#3a3a3a", "flat", CORK),
        ("flask_oil", "#d8b860", "flat", CORK), ("flask_holy_water", "#c8e8f8", "flat", SILVER), ("flask_alchemists_fire", "#f07020", "flat", RAG),
        ("vial_acid", "#a8e030", "tall", CORK), ("vial_antitoxin", "#e8f0d8", "tall", CORK), ("vial_perfume", "#e8a0d0", "bulb", GOLD),
        ("vial_empty", GLASS, "tall", CORK), ("bottle_ink", "#1a1a2a", "square", CORK), ("vial_ruby_dust", "#d2283c", "tall", CORK),
        ("vial_diamond_dust", "#e0f0ff", "tall", SILVER), ("bottle_universal_solvent", "#e8e8a0", "square", SILVER), ("bottle_sovereign_glue", "#f4f0e0", "square", GOLD),
        ("flask_iron", "#5a5a64", "tall", IRON), ("bottle_efreeti", "#c88a3a", "bulb", BRASS), ("bottle_eversmoking", "#7a7a80", "bulb", METAL_DARK),
        ("decanter_endless_water", "#4a9ad8", "bulb", GOLD)):
    full = .99 if shape == "tall" and name.startswith("vial_") and "dust" in name else (.0 if name == "vial_empty" else .62)
    add(f"item_{name}", lambda l=liquid, sh=shape, st=stopper, f=full: flask(l, sh, stopper=st, fill=f))
for dmg, liquid in (("acid", "#9ad02a"), ("cold", "#9ad8f0"), ("fire", "#f06a2a"), ("force", "#c8a0f0"), ("lightning", "#f0e858"), ("necrotic", "#4a2a4a"),
                    ("poison", "#4a8a3a"), ("psychic", "#e070d0"), ("radiant", "#fff4c0"), ("thunder", "#5a6ab0")):
    add(f"item_potion_resist_{dmg}", lambda l=liquid: flask(l, "square", stopper=SILVER))
for name, liquid in (("assassins_blood", "#96141e"), ("burnt_othur_fumes", "#6e6e69"), ("crawler_mucus", "#becd5a"), ("drow_poison", "#3c1e50"),
                     ("essence_of_ether", "#c8beeb"), ("malice", "#692878"), ("midnight_tears", "#1e2878"), ("oil_of_taggit", "#c88c28"),
                     ("pale_tincture", "#e1e1d2"), ("purple_worm_poison", "#8c3caa"), ("serpent_venom", "#78aa28"), ("torpor", "#6e5032"),
                     ("truth_serum", "#e696be"), ("wyvern_poison", "#d2501e"), ("basic_poison", "#3a7a2a")):
    add(f"item_poison_{name}", lambda l=liquid: flask(l, "cone", glass=GLASS_DARK, stopper=INK, fill=.75))
add("item_bottle_glass", lambda: flask("#6a9a6a", "tall", glass="#8ab88a", fill=0.0))
add("item_jug_milk", lambda: jug(CLAY, glaze="#f0ece0", liquid="#f8f8f0"))
add("item_jug_pitcher", lambda: jug("#c89a6a", glaze="#3a6aa8"))
add("item_tankard", lambda: tankard())
add("item_mug_ale", lambda: tankard(WOOD, WOOD_DARK, lid=False, foam="#f8f0d8"))
add("item_waterskin", lambda: waterskin())
add("item_waterskin_empty", lambda: waterskin(full=False))
add("item_jar_honey", lambda: jar("#e8a830", lid="#e8dcc0"))
add("item_jar_remedy", lambda: jar("#2ab0a8", lid="#6a4a2a", height=7))
add("item_salve_restorative", lambda: tonic("#e0e8c8", pot="#f0ece0", lid=GOLD))
add("item_salve_eye", lambda: tonic("#9ad0d0", pot="#c8a070"))
add("item_pigments", lambda: pots())

# Scrolls, sheets, books.
for name, ribbon in (("scroll_cure_wounds", "#d83a3a"), ("scroll_light", "#f0d040"), ("scroll_misty_step", "#6a8ab0"), ("scroll_sleep", "#8a5ab0")):
    add(f"item_{name}", lambda r=ribbon: scroll(ribbon=r))
add("item_letter", lambda: sheet(PARCHMENT, seal=WAX_RED, folded=True))
add("item_paper", lambda: sheet(PAPER, lines=None))
add("item_parchment", lambda: sheet(PARCHMENT, lines=None))
add("item_case_map", lambda: tube_case(LEATHER, LEATHER_DARK), "Grip")
add("item_bandage", lambda: bandage())
for name, cover, emblem, h in (
        ("tome_magic_missile", "#5a3a8a", "#e0e0ff", 16), ("tome_fireball", "#a82a1a", "#f0a020", 18), ("tome_burning_hands", "#d86a1a", "#f0d040", 16),
        ("spellbook", "#2a3a6a", TRIM, 18), ("tome_clear_thought", "#6a7a8a", "#e0e8f0", 20), ("tome_leadership", "#a88a2a", "#f8e8a0", 20),
        ("tome_understanding", "#2a6a4a", "#a0e0b0", 20), ("manual_bodily_health", "#8a2a2a", "#f0c0a0", 20), ("manual_gainful_exercise", "#a87a4a", "#f0d8a0", 20),
        ("manual_golems_clay", "#9a6a4a", "#d8a878", 20), ("manual_golems_flesh", "#b88a7a", "#6a2a2a", 20), ("manual_golems_iron", "#5a5e66", "#c0c8d0", 20),
        ("manual_golems_stone", "#8a8a80", "#d8d8c8", 20), ("manual_quickness", "#4a8ac8", "#f0f0ff", 20)):
    add(f"item_{name}", lambda c=cover, e=emblem, hh=h: tome(c, hh, emblem=e), "Hang")

# Food.
add("item_apple", lambda: fruit("#c8302a"))
add("item_pumpkin", lambda: fruit("#e8782a", r=6.5, squash=.75, ribs="#c85a1a", leaf=None, stem=GREEN_DARK))
add("item_carrot", lambda: root("#f0782a"))
add("item_bitterroot", lambda: root("#7a4a7a", leaf="#2e6a2a", length=12, r=2.6))
add("item_trout", lambda: fish())
add("item_trout_grilled", lambda: fish("#b8783a", "#d8a060", "#8a5024", spots=None, cooked=True))
add("item_bread", lambda: loaf())
add("item_festival_loaf", lambda: loaf("#d8a056", braid=True, seeds="#f0e0b0", length=15))
add("item_cheese", lambda: wedge())
add("item_egg", lambda: egg())
add("item_carrot_soup", lambda: bowl("#f0923a", spoon=True))
add("item_pumpkin_stew", lambda: bowl("#b06a34", chunks="#e8a050"))
add("item_apple_pie", lambda: pie())
add("item_rations", lambda: bundle("#c8b48a", length=16, r=3.4, flat=.75))
add("item_wheat", lambda: sheaf())
add("item_flour", lambda: sack("#e8dec4", height=12, width=5, mark=("dot", "#a89c80")))
add("item_animal_feed", lambda: sack("#a8946a", height=12, width=5.5, spill="#d8c070"))
for name, picture, seeds in (("seeds_wheat", "#d6b25c", "#b89040"), ("seeds_carrot", "#f0782a", "#8a6a3a"), ("seeds_pumpkin", "#e8782a", "#f0e0b0")):
    add(f"item_{name}", lambda p=picture, s=seeds: seed_packet(picture=p, seeds=s))
add("item_mushroom_red_cap", lambda: mushroom())
add("item_herb_healing", lambda: herb(flower="#f0f0f0"))
add("item_moonpetal", lambda: flower())
add("item_feverleaf", lambda: leaf_of("#7a9a3a", "#3a5a1a"))
add("item_mistletoe", lambda: herb("#4a8a3a", flower="#f4f4e8", stems=4, length=10))
add("item_incense_herbs", lambda: herb("#6e5a3a", flower="#8a4a8a", tie="#3a2a1a", stems=5, length=11))
add("item_incense_block", lambda: incense_block())

# Coins, gems, jewellery, keys.
for name, metal in (("gold", "#e8c048"), ("silver", "#c8ccd4"), ("copper", "#c47a48"), ("electrum", "#d8d088"), ("platinum", "#e0e8f0")):
    add(f"item_coins_{name}", lambda m=metal: coins(m))
for name, color, cut in (
        ("ruby", "#c81e3a", "round"), ("diamond", "#e0f4ff", "brilliant"), ("pearl", "#f0ece6", "pearl"), ("gem_air", "#6aa0e8", "brilliant"),
        ("gem_earth", "#e8d040", "brilliant"), ("gem_fire", "#e83a2a", "brilliant"), ("gem_water", "#2ab06a", "brilliant"), ("gem_brightness", "#fff0a0", "prism"),
        ("gem_seeing", "#40c0b0", "drop"), ("pearl_of_power", "#c8b0e8", "pearl"), ("bead_of_force", "#2a2a40", "pearl"), ("crystal", "#d8f0f8", "rough"),
        ("ioun_absorption", "#c8b8e8", "pearl"), ("ioun_agility", "#a01a2a", "round"), ("ioun_awareness", "#1a2a7a", "brilliant"), ("ioun_fortitude", "#e888a8", "brilliant"),
        ("ioun_greater_absorption", "#88c0a0", "pearl"), ("ioun_insight", "#40a8f8", "round"), ("ioun_intellect", "#c8406a", "round"), ("ioun_leadership", "#d8a0b8", "round"),
        ("ioun_mastery", "#a8e0a0", "prism"), ("ioun_protection", "#c89090", "prism"), ("ioun_regeneration", "#f8f4f0", "drop"), ("ioun_reserve", "#9a2ad8", "prism"),
        ("ioun_strength", "#a8c8f0", "brilliant"), ("ioun_sustenance", "#e8f8f8", "drop")):
    add(f"item_{name}", lambda c=color, cu=cut: gem(c, cu))
add("item_ring_platinum", lambda: ring_band("#e0e8f0"))
add("item_ring_signet", lambda: ring_band(GOLD, signet=True))
RINGS = (
    ("animal_influence", COPPER, "#4aa04a"), ("djinni_summoning", GOLD, "#40c0c0"), ("air_command", SILVER, "#c8e8ff"), ("earth_command", BRONZE, "#8a5a2a"),
    ("fire_command", GOLD, "#e83a2a"), ("water_command", SILVER, "#2a6ad8"), ("evasion", SILVER, "#7a7a80"), ("feather_falling", SILVER, "#f8f8f8"),
    ("free_action", IRON, "#e8a830"), ("invisibility", GOLD, "#eef6fa"), ("jumping", COPPER, "#a8e040"), ("mind_shielding", SILVER, "#8a4ad8"),
    ("protection", SILVER, "#5a7a9a"), ("regeneration", GOLD, "#2ab04a"), ("shooting_stars", SILVER, "#1a1a5a"), ("spell_storing", GOLD, "#2a3ab0"),
    ("spell_turning", "#e0e8f0", "#c8d8e8"), ("swimming", SILVER, "#2a9a8a"), ("telekinesis", GOLD, "#a040c0"), ("the_ram", IRON, "#b0a080"),
    ("three_wishes", "#e0e8f0", "#ffffff"), ("warmth", COPPER, "#f07a2a"), ("water_walking", SILVER, "#6ad0e8"), ("x_ray_vision", GOLD, "#f8f0a0"),
    ("resist_acid", IRON, "#9ad02a"), ("resist_cold", IRON, "#9ad8f0"), ("resist_fire", IRON, "#f06a2a"), ("resist_force", IRON, "#c8a0f0"),
    ("resist_lightning", IRON, "#f0e858"), ("resist_necrotic", IRON, "#4a2a4a"), ("resist_poison", IRON, "#4a8a3a"), ("resist_psychic", IRON, "#e070d0"),
    ("resist_radiant", IRON, "#fff4c0"), ("resist_thunder", IRON, "#5a6ab0"))
for name, metal, stone in RINGS:
    add(f"item_ring_{name}", lambda m=metal, s=stone: ring_band(m, s))
for name, metal, stone, shape, extra in (
        ("locket", SILVER, None, "heart", {}), ("amulet", GOLD, "#3a6ad8", "disc", {}), ("emblem", SILVER, "#f0f0f0", "star", {}),
        ("reliquary", GOLD, "#a03a3a", "box", {}), ("amulet_health", GOLD, "#c8302a", "drop", {}), ("amulet_proof_detection", SILVER, "#1a1a1a", "disc", {}),
        ("amulet_planes", GOLD, "#6a2ad8", "star", {}), ("brooch_shielding", SILVER, "#6aa0d8", "brooch", {}), ("medallion_thoughts", GOLD, "#a0e0e8", "disc", {"size": 4.0}),
        ("necklace_adaptation", SILVER, None, "drop", {"beads": ("#c8ccd4", "#9aa0a8")}), ("necklace_fireballs", GOLD, "#f07020", "disc", {"beads": ("#f07020", "#e8a020")}),
        ("necklace_prayer_beads", "#8a5a2c", "#f0f0f0", "star", {"beads": ("#8a5a2c", "#f0ece0")}), ("periapt_health", GOLD, "#e8306a", "drop", {}),
        ("periapt_proof_poison", SILVER, "#3a9a3a", "drop", {}), ("periapt_wound_closure", SILVER, "#f0f0f0", "drop", {}), ("scarab_protection", GOLD, "#2a8a8a", "scarab", {}),
        ("talisman_pure_good", GOLD, "#f8f8f8", "star", {"size": 4.0}), ("talisman_sphere", SILVER, "#141018", "disc", {"size": 4.0}),
        ("talisman_ultimate_evil", "#3a2a2a", "#c81e1e", "star", {"size": 4.0}), ("luckstone_cord", "#8a6a4a", "#c89a6a", "drop", {"chain": "#8a6a4a"})):
    add(f"item_{name}", lambda m=metal, s=stone, sh=shape, e=extra: pendant(m, s, sh, **e))
for name, metal, stone, cloth in (("circlet_blasting", GOLD, "#e83a2a", False), ("headband_intellect", "#3a5aa8", "#f0f0ff", True)):
    add(f"item_{name}", lambda m=metal, s=stone, c=cloth: circlet(m, s, c))
for name, metal, kind in (("key_iron", IRON, "ring"), ("key_bronze", BRONZE, "trefoil"), ("key_room", BRASS, "square"), ("key_greta", COPPER, "ring"),
                         ("key_dagny", SILVER, "trefoil"), ("key_stone_house", "#5a5e66", "square")):
    add(f"item_{name}", lambda m=metal, b=kind: key(m, b))

# Wands, rods, staffs.
WANDS = (("binding", "#5a3a2a", "#c8a040", "point"), ("enemy_detection", "#7a4a2a", "#e83a2a", "orb"), ("fear", "#2a2a2a", "#8a2ad8", "point"),
         ("fireballs", "#8a3a1a", "#f07020", "orb"), ("lightning_bolts", "#4a4a6a", "#f0e858", "star"), ("magic_detection", "#9a7a5a", "#a0d0f8", "point"),
         ("magic_missiles", "#5a3a8a", "#e0e0ff", "star"), ("paralysis", "#6a7a8a", "#a0e8f8", "point"), ("polymorph", "#3a6a3a", "#e070d0", "orb"),
         ("secrets", "#3a2a3a", "#c8c8c8", "point"), ("war_mage_1", "#7a5a3a", "#a8b0b8", "point"), ("war_mage_2", "#7a5a3a", "#c8ccd4", "star"),
         ("war_mage_3", "#7a5a3a", "#e8c048", "orb"), ("web", "#d8d8d0", "#f8f8f8", "star"), ("wonder", "#a03a8a", "#f0d040", "star"),
         ("plain", "#7a4a2a", "#e8e0d0", "point"), ("yew", "#9a6a3a", GREEN_LEAF, "point"))
for name, wood, tip, shape in WANDS:
    add(f"item_wand_{name}", lambda w=wood, t=tip, sh=shape: wand(w, t, length=22, tip_shape=sh))
for name, metal, head, shape, g in (("absorption", IRON, "#3a3a5a", "knob", "#8a4ad8"), ("alertness", SILVER, SILVER, "flanged", "#e8c048"), ("rulership", GOLD, GOLD, "crown", "#c81e3a"),
                                    ("security", BRONZE, BRONZE, "knob", "#2ab06a"), ("lordly_might", GOLD, IRON, "flanged", None), ("immovable", IRON, IRON, "crown", None),
                                    ("plain", IRON, METAL, "knob", None)):
    add(f"item_rod_{name}", lambda m=metal, h=head, sh=shape, gg=g: rod_of(m, h, head_shape=sh, gem_color=gg))
for name, wood, top, shape in (("charming", "#8a5a6a", "#f080a0", "orb"), ("fire", "#5a2a1a", "#f07020", "crystal"), ("frost", "#c8d8e8", "#a0e0f8", "crystal"),
                               ("healing", "#d8c8a0", "#f8f8f0", "orb"), ("power", "#3a3a5a", "#8a4ad8", "crystal"), ("striking", "#6a4a2a", IRON, "fork"),
                               ("swarming_insects", "#6a6a2a", "#3a3a1a", "leaves"), ("the_magi", "#2a2a3a", "#f0f0ff", "orb"), ("the_python", "#3a5a2a", "#6aa03a", "snake"),
                               ("the_woodlands", "#6a4a2a", "#4a9a3a", "leaves"), ("thunder_lightning", "#4a4a6a", "#f0e858", "fork"), ("withering", "#3a2a2a", "#4a3a4a", "curl"),
                               ("arcane_focus", WOOD, "#6aa0e8", "crystal"), ("druidic", WOOD, GREEN_LEAF, "curl"), ("totem", "#8a5a2c", "#b0302a", "leaves")):
    length = 24 if name == "totem" else 88
    add(f"item_staff_{name}", lambda w=wood, t=top, sh=shape, l=length: staff_of(w, t, l, sh), "Upright")

# Bags and containers.
add("item_pouch", lambda: sack(LEATHER, LEATHER_DARK, height=8, width=3.5))
add("item_pouch_components", lambda: sack("#6a4a2a", "#3a2a1a", height=8, width=3.6, mark=("star", TRIM)))
add("item_sack", lambda: sack("#c8b48a", height=14, width=6))
add("item_bag_sand", lambda: sack("#d8c090", "#8a6a3a", height=7, width=3, spill="#e8d8a8"))
add("item_bag_ball_bearings", lambda: sack("#8a8a80", height=8, width=3.5, spill=METAL))
add("item_bag_of_holding", lambda: sack("#3a2a4a", TRIM, height=12, width=5, mark=("star", TRIM)))
add("item_bag_of_beans", lambda: sack("#6a7a3a", height=8, width=3.6, spill="#a07a4a"))
add("item_bag_of_devouring", lambda: sack("#4a1a1a", "#1a1a1a", height=11, width=5, mark=("vee", "#e8e0d0")))
for name, fur in (("gray", "#8a8a8a"), ("rust", "#a0522d"), ("tan", "#c8a878")):
    add(f"item_bag_of_tricks_{name}", lambda f=fur: sack(f, shade(f, .6), height=9, width=4, mark=("ring", shade(f, .6))))
for name, color in (("disappearance", "#c8ccd4"), ("dryness", "#d8c8a0"), ("sneezing", "#e8a040")):
    add(f"item_dust_{name}", lambda c=color: sack(c, LEATHER_DARK, height=6, width=3, spill=shade(c, 1.15)))
add("item_saddlebags", lambda: saddlebags())
add("item_quiver", lambda: quiver(), "Back")
add("item_quiver_efficient", lambda: quiver("#3a6a3a", "#f0e8c0", count=7), "Back")
add("item_case_bolts", lambda: quiver(WOOD, case_only=True, heads=METAL, length=16), "Back")
add("item_chest", lambda: chest_box())
add("item_folding_boat", lambda: chest_box("#a07a4a", band=WOOD_DARK, lock=WOOD_DARK, round_lid=False, width=12, height=6))
add("item_alms_box", lambda: alms_box())
for name, color, flap, roll, trim in (("burglar", "#4a4a4a", "#2a2a2a", None, None), ("diplomat", "#2a4a8a", "#1a2a5a", None, TRIM),
                                      ("dungeoneer", "#7a5a3a", "#4a3020", "#c8a870", None), ("entertainer", "#a82a2a", "#6a1a1a", None, "#e8c040"),
                                      ("explorer", "#4a6a3a", "#2a4a2a", "#5a6a3a", None), ("priest", "#e8e0d0", "#a89a7a", None, TRIM),
                                      ("scholar", "#2a2a5a", "#1a1a3a", PARCHMENT, None), ("haversack", "#5a6a3a", "#3a4a2a", None, BRASS)):
    add(f"item_pack_{name}", lambda c=color, f=flap, r=roll, t=trim: backpack_of(c, f, r, t), "Back")

# Rope and chain.
add("item_rope_hemp", lambda: coil("#c8a870"))
add("item_rope_silk", lambda: coil("#f0ece0", thick=1, r=6.0, turns=4))
add("item_string", lambda: coil("#e8dcc0", thick=1, r=4.0, turns=3))
add("item_chain", lambda: coil(METAL, thick=2, r=6.5, turns=2, link=METAL_DARK))
add("item_rope_climbing", lambda: coil("#c8a870", end=BRASS, turns=4))
add("item_rope_entanglement", lambda: coil("#5a8a3a", turns=3))

# Lights.
add("item_candle", lambda: candle(), "Upright")
add("item_candle_invocation", lambda: candle("#e8d0f0", GOLD, "#a040e0"), "Upright")
add("item_lamp", lambda: oil_lamp(), "Upright")
add("item_lantern_bullseye", lambda: lantern_of(shutter=METAL_DARK), "Hang")
add("item_lantern_revealing", lambda: lantern_of(SILVER, "#c8e8ff"), "Hang")

# Adventuring gear.
add("item_bedroll", lambda: bedroll())
add("item_blanket", lambda: bedroll("#a8442a", "#e0c070", blanket=True))
add("item_crowbar", lambda: crowbar())
add("item_hammer_sledge", lambda: hammer_of(56, w=6, h=11))
add("item_piton", lambda: spike(eye=True))
add("item_spike", lambda: spike(length=14))
add("item_tent", lambda: tent())
add("item_ink_pen", lambda: quill())
add("item_chalk", lambda: stick("#f4f4ee", 8, 2))
add("item_sealing_wax", lambda: stick(WAX_RED, 10, 2))
add("item_mirror", lambda: hand_mirror())
add("item_magnifier", lambda: magnifier())
add("item_hourglass", lambda: hourglass())
add("item_bell", lambda: bell(), "Hang")
add("item_barrel", lambda: barrel())
add("item_basket", lambda: basket())
add("item_bucket", lambda: bucket(), "Hang")
add("item_pot_iron", lambda: pot())
add("item_mess_kit", lambda: pot("#a8aeb8", legs=False))
add("item_ladder", lambda: ladder())
add("item_lock", lambda: padlock())
add("item_manacles", lambda: manacles())
add("item_shackles_dimensional", lambda: manacles("#6a4a9a", "#3a2a5a"))
add("item_scales", lambda: scales())
add("item_shovel", lambda: shovel())
add("item_spyglass", lambda: spyglass())
add("item_tinderbox", lambda: tinderbox())
add("item_whetstone", lambda: whetstone())
add("item_soap", lambda: soap())
add("item_dice", lambda: dice())
add("item_cards", lambda: cards())
add("item_deck_illusions", lambda: cards("#3a5a9a", "#e8e8f8"))
add("item_deck_many_things", lambda: cards("#1a1a1a", "#f0d8a0"))
add("item_abacus", lambda: abacus())
add("item_grappling_hook", lambda: grappling_hook())
add("item_hunting_trap", lambda: trap_jaws())
add("item_caltrops", lambda: caltrops())
add("item_block_and_tackle", lambda: pulley())
add("item_ram", lambda: ram())
add("item_censer", lambda: censer(), "Hang")
add("item_censer_air", lambda: censer(SILVER, "#e8f0ff"), "Hang")
add("item_whistle", lambda: whistle())
add("item_knife", lambda: knife())
add("item_pole", lambda: stick(WOOD, 100, 2))
add("item_mortar", lambda: mortar())
add("item_tongs", lambda: tongs())
add("item_old_boot", lambda: boot_one())
add("item_climbers_kit", lambda: sack("#6a5a3a", height=10, width=4.5, mark=("cross", METAL)))
add("item_mirror_life_trapping", lambda: big_mirror())
add("item_flower_pot", lambda: flower_pot())

# Tool kits: a case each, its colour and the picture on its front.
KITS = (("alchemist", "#4a6a4a", "dot", "#8ad0e0"), ("brewer", "#7a4a2a", "ring", "#e8a830"), ("calligrapher", "#2a2a2a", "bar", "#f0ece0"),
        ("carpenter", "#c89a5a", "vee", IRON), ("cartographer", "#2a4a7a", "cross", BRASS), ("cobbler", "#4a3020", "dot", "#c83a2a"),
        ("cook", "#7a7e86", "ring", "#f0ece0"), ("glassblower", "#d8c090", "dot", "#6ab0e0"), ("jeweler", "#5a2a6a", "star", GOLD),
        ("leatherworker", "#a87a4a", "bar", "#4a3020"), ("mason", "#8a8a84", "cross", "#f0f0f0"), ("painter", "#e8e0d0", "star", "#c8302a"),
        ("potter", "#b86a44", "ring", "#5a3a2a"), ("smith", "#3a3a3a", "cross", "#f07020"), ("tinker", BRASS, "star", IRON),
        ("weaver", "#c8b070", "vee", "#3a6aa8"), ("woodcarver", "#5e3c1e", "vee", "#e0c090"), ("navigator", "#2a6a8a", "star", BRASS),
        ("thieves", "#1a1a1a", "bar", SILVER), ("disguise", "#a83a3a", "ring", "#f0a0b0"), ("forgery", "#2a4a2a", "bar", GOLD),
        ("herbalism", "#3a6a2a", "cross", "#a0e070"), ("healer", "#f0ece0", "cross", "#c8302a"), ("poisoner", "#2a2a2a", "dot", "#6ad02a"))
for name, color, mark, mc in KITS:
    add(f"item_kit_{name}", lambda c=color, m=mark, k=mc: case(c, mark=m, mark_color=k))

# Clothes and armour, folded; headgear, boots, gloves, belts, cloaks.
CLOTHES = (("tunic_blue", "#2e6fdb", "#2457ab"), ("tunic_green", "#2e8b57", "#246c44"), ("tunic_red", "#b03a2e", "#892d24"), ("elder_garb", "#7b4fa0", "#603e7d"),
           ("villager_clothes", "#2e9d5b", "#4a2c14"), ("merchant_dress", "#7a3a8a", "#5f2d6c"), ("guard_uniform", "#2b4c8c", "#c8a03c"), ("goblin_rags", "#5d4037", "#49322b"),
           ("baker_whites", "#f2ece0", "#bdb8af"), ("innkeeper_dress", "#7a4a8a", "#f0ece0"), ("herbalist_robe", "#43a04f", "#2e7a3a"), ("priest_robe", "#5a3a22", "#c8a03c"),
           ("miller_smock", "#8a8070", "#6c6457"), ("fisher_coat", "#c8ac34", "#9c8629"), ("crier_coat", "#a82a2a", "#e8c040"), ("farmer_clothes", "#c9a25a", "#6a4a2a"),
           ("farm_dress", "#3f5f8f", "#e8dcc0"), ("smith_apron", "#6b5040", "#3a2a1a"), ("villager_dress", "#38c06f", "#247a47"), ("hero_f", "#2e6fdb", "#e8dcc0"),
           ("elder_f", "#9660c3", "#603e7d"), ("goblin_f", "#6a5040", "#3a2a1a"), ("merchant", "#7a3a8a", "#c8a03c"), ("merchant_f", "#6a3a7a", "#e8c040"),
           ("guard", "#223b6d", "#a0a8b0"), ("wizard", "#3b3b9e", "#e8c040"), ("wizard_f", "#6a2a8e", "#e8c040"), ("nomad", "#e8d8b0", "#b5a889"),
           ("nomad_f", "#c8643a", "#f0d8a0"), ("blacksmith_f", "#533e32", "#8a6a50"), ("noble_m", "#b0306a", "#e8c040"), ("noble", "#d73b81", "#f0e0f0"),
           ("bandit", "#5a3a2a", "#3a3a33"), ("bandit_f", "#3a4a2a", "#2d3a21"), ("common", "#9a8a6a", "#6a5a4a"), ("costume", "#c84a8a", "#f0d040"),
           ("fine", "#3a2a6a", "#e8c040"), ("travelers", "#6a5a3a", "#3a5a3a"), ("robes", "#5a4a8a", "#3a2a5a"), ("vestments", "#f0ece0", "#c8a03c"))
DRESSES = {"merchant_dress", "innkeeper_dress", "farm_dress", "villager_dress", "hero_f", "elder_f", "merchant_f", "wizard_f", "nomad_f", "noble"}
ROBES = {"herbalist_robe", "priest_robe", "elder_garb", "wizard", "robes", "vestments"}
APRONS = {"smith_apron", "baker_whites", "blacksmith_f", "miller_smock"}
for name, main, trim in CLOTHES:
    kw = dict(trim=trim, collar=trim)
    if name in DRESSES:
        kw["skirt"] = main
    if name in ROBES:
        kw.update(belt=trim, length=14)
    if name in APRONS:
        kw.update(pattern="stripes" if name == "baker_whites" else None, belt=LEATHER_DARK)
    if "rags" in name or "goblin" in name:
        kw.update(pattern="fur", trim=None)
    add(f"item_clothes_{name}", lambda m=main, k=kw: folded(m, **k))
ROBES_MAGIC = (("eyes", "#4a6a8a", "#f0f0f0", "rings"), ("scintillating", "#c84ac8", "#40c0f0", "stripes"), ("stars", "#1a1a4a", "#f0f0a0", "studs"),
               ("archmagi", "#e8e8f0", "#c8a03c", None), ("useful_items", "#6a4a2a", "#e8c040", "studs"))
for name, main, trim, pattern in ROBES_MAGIC:
    add(f"item_robe_{name}", lambda m=main, t=trim, p=pattern: folded(m, trim=t, collar=t, pattern=p, belt=t, length=14))
ARMOUR = (("leather", "#8a5a30", LEATHER_DARK, None, None), ("padded", "#c8b890", "#8a7a5a", "quilted", None), ("studded", "#7a4a2a", METAL_DARK, "studs", None),
          ("hide", "#8a6a4a", "#5a4030", "fur", None), ("chain_shirt", MAIL, MAIL_DARK, "mail", None), ("chain_mail", MAIL, LEATHER_DARK, "mail", MAIL_DARK),
          ("scale", "#8a949f", "#5a606a", "scales", METAL_DARK), ("breastplate", METAL, METAL_DARK, "plates", None), ("half_plate", METAL, METAL_DARK, "plates", METAL),
          ("ring_mail", "#7a6a5a", METAL_DARK, "rings", None), ("splint", "#8a8e96", "#4a4e56", "strips", METAL_DARK), ("plate", "#b8c0cc", "#7a8290", "plates", "#b8c0cc"),
          ("adamantine", "#2a3448", "#6a7a9a", "plates", "#2a3448"), ("invulnerability", "#c8ccd4", GOLD, "plates", GOLD), ("resistance", MAIL, "#a82a2a", "mail", "#a82a2a"),
          ("vulnerability", "#8a6a6a", "#4a2a2a", "plates", "#8a6a6a"), ("demon", "#5a1a1a", "#1a0a0a", "plates", "#8a2a1a"), ("dwarven_plate", "#9a8a6a", BRONZE, "plates", BRONZE),
          ("elven_chain", "#c8d8d0", "#8aa898", "mail", None), ("mithral", "#c8d4e8", "#8a9ab8", "mail", None), ("glamoured_studded", "#5a2a6a", TRIM, "studs", None),
          ("etherealness", "#d8e0f0", "#a8b8d8", "plates", "#d8e0f0"))
for name, main, trim, pattern, shoulders in ARMOUR:
    add(f"item_armour_{name}", lambda m=main, t=trim, p=pattern, s=shoulders: folded(m, trim=t, pattern=p, shoulders=s, length=14, width=14))
for name, scale in (("black", "#2a2a30"), ("blue", "#2a5ab0"), ("brass", "#c8a050"), ("bronze", "#a87030"), ("copper", "#c87048"),
                    ("gold", "#e8c040"), ("green", "#3a8a3a"), ("red", "#b02a2a"), ("silver", "#c8ccd8"), ("white", "#f0f0f0")):
    add(f"item_armour_dragon_{name}", lambda c=scale: folded(c, trim=shade(c, .6), pattern="scales", shoulders=shade(c, .8), length=14))
for name, main, trim, pattern in (("padded", "#c8b890", "#8a7a5a", "quilted"), ("leather", "#8a5a30", LEATHER_DARK, None), ("studded", "#7a4a2a", METAL_DARK, "studs"),
                                  ("hide", "#8a6a4a", "#5a4030", "fur"), ("chain_shirt", MAIL, MAIL_DARK, "mail"), ("scale", "#8a949f", "#5a606a", "scales"),
                                  ("breastplate", METAL, METAL_DARK, "plates"), ("half_plate", METAL, "#a82a2a", "plates"), ("ring_mail", "#7a6a5a", METAL_DARK, "rings"),
                                  ("chain_mail", MAIL, "#a82a2a", "mail"), ("splint", "#8a8e96", "#4a4e56", "strips"), ("plate", "#b8c0cc", "#a82a2a", "plates")):
    add(f"item_barding_{name}", lambda m=main, t=trim, p=pattern: folded(m, trim=t, pattern=p, width=22, length=16, thick=5, belt=LEATHER_DARK))
for name, metal, kind, trim, plume, g in (("iron_helmet", IRON, "helmet", None, None, None), ("leather_cap", LEATHER, "cap", LEATHER_DARK, None, None),
                                          ("hat_disguise", "#3a2a4a", "hat", "#a82a2a", None, None), ("helm_brilliance", SILVER, "helmet", GOLD, None, "#f0f0ff"),
                                          ("helm_languages", BRONZE, "helmet", None, "#3a6ad8", None), ("helm_telepathy", SILVER, "cap", "#8a4ad8", None, "#8a4ad8"),
                                          ("helm_teleportation", "#5a6a7a", "helmet", None, "#e8e8f0", "#40c0f0"), ("wool_hood", CLOAK, "hood", None, None, None)):
    add(f"item_{name}", lambda m=metal, k=kind, t=trim, p=plume, gg=g: helm(m, k, t, p, gg))
for name, lens, strap, frame in (("eyes_charming", "#f080a0", None, "#e8d0d0"), ("eyes_minute_seeing", "#e8f4f8", None, SILVER),
                                 ("eyes_eagle", "#e8c040", None, GOLD), ("goggles_night", "#2a4a3a", LEATHER_DARK, BRASS)):
    add(f"item_{name}", lambda le=lens, s=strap or "#e8e0d8", f=frame: goggles(le, s, f))
for name, leather, cuff, wing, low in (("elvenkind", "#4a6a3a", None, None, False), ("levitation", "#6a7a9a", "#c8d8f0", None, False),
                                       ("speed", "#a82a2a", "#e8c040", None, False), ("striding", "#a8845a", BRONZE, None, False),
                                       ("winterlands", "#e8e8e8", "#c8c0b0", None, False), ("spider_climbing", "#2a2a2a", "#6a2a6a", None, True),
                                       ("winged", "#c8a878", None, "#f0f0f0", False)):
    add(f"item_boots_{name}", lambda le=leather, c=cuff, w=wing, lo=low: boots(le, cuff=c, wing=w, low=lo))
add("item_gauntlets_ogre", lambda: gloves(IRON, metal=True))
add("item_gloves_missile_snaring", lambda: gloves("#8a5a30", cuff="#a82a2a"))
add("item_gloves_swimming", lambda: gloves("#2a8a8a", cuff="#1a5a5a"))
add("item_bracers_archery", lambda: bracers("#4a6a3a", BRASS))
add("item_bracers_defense", lambda: bracers(IRON, SILVER))
for name, leather, buckle, g in (("dwarvenkind", "#6a4a2a", GOLD, "#c81e3a"), ("giant_hill", "#8a6a3a", BRASS, "#8a6a3a"), ("giant_stone", "#6a6a6a", IRON, STONE),
                                 ("giant_frost", "#a8c8e0", SILVER, "#e0f4ff"), ("giant_fire", "#8a2a1a", GOLD, "#f07020"), ("giant_cloud", "#e0e0f0", SILVER, "#ffffff"),
                                 ("giant_storm", "#2a3a6a", GOLD, "#f0e858")):
    add(f"item_belt_{name}", lambda le=leather, b=buckle, gg=g: belt(le, b, gem_color=gg))
for name, cloth, lining, clasp, hood in (("mountebank", "#c83a3a", "#f0d040", GOLD, False), ("arachnida", "#1a1a1a", "#5a1a5a", SILVER, True),
                                         ("displacement", "#3a2a5a", "#6a5a9a", SILVER, True), ("elvenkind", "#5a6a4a", "#3a4a3a", BRONZE, True),
                                         ("protection", "#2a4a8a", "#c8a03c", GOLD, True), ("bat", "#2a2226", "#4a3a3a", IRON, False),
                                         ("manta_ray", "#2a6a8a", "#a0d0e0", SILVER, True), ("spell_resistance", "#6a2a6a", "#e8c040", GOLD, False)):
    add(f"item_cloak_{name}", lambda c=cloth, li=lining, cl=clasp, h=hood: cloak(c, li, cl, hood=h))

# Ammunition.
add("item_arrows", lambda: arrows())
add("item_bolts", lambda: arrows(METAL_DARK, "#8a6a4a", length=20, count=5))
add("item_arrows_slaying", lambda: arrows("#1a1a1a", "#a82a2a"))
add("item_arrows_plus_1", lambda: arrows(METAL, "#3a6ad8"))
add("item_arrows_silvered", lambda: arrows("#e8eef8", "#f8f8f8"))
add("item_sling_bullets", lambda: bullets())
add("item_firearm_bullets", lambda: bullets("#4a4e58"))
add("item_blowgun_needles", lambda: needles())

# Instruments.
add("item_lute", lambda: lute())
add("item_viol", lambda: lute("#8a3a1a", length=40, body_r=7.5, viol=True))
add("item_lyre", lambda: lyre())
add("item_flute", lambda: flute())
add("item_shawm", lambda: flute("#7a4a2a", length=30, bell_r=True))
add("item_pan_flute", lambda: pan_flute())
add("item_pipes_haunting", lambda: pan_flute("#3a3a4a", "#8a2ad8"))
add("item_pipes_sewers", lambda: pan_flute("#6a6a3a", "#3a4a2a"))
add("item_drum", lambda: drum())
add("item_bagpipes", lambda: bagpipes())
add("item_dulcimer", lambda: dulcimer())
for name, color, rim in (("hunting", "#d8c8a0", BRASS), ("blasting", "#3a2a2a", "#c83a2a"), ("valhalla_silver", SILVER, "#e8eef8"),
                         ("valhalla_brass", BRASS, "#e8c860"), ("valhalla_bronze", BRONZE, "#c89048"), ("valhalla_iron", IRON, "#5a5e66")):
    add(f"item_horn_{name}", lambda c=color, r=rim: horn(c, r))

# Herbs, ore and materials.
for name, rock, vein, shine in (("copper_ore", STONE, "#c47a48", None), ("iron_ore", "#7a6a5a", "#a0522d", None), ("silver_ore", STONE_DARK, "#e8eef8", None),
                                ("coal", "#2a2a2e", None, "#5a5a66"), ("stone_earth", "#8a7a5a", "#5a4a2a", None)):
    add(f"item_{name}", lambda r=rock, v_=vein, s=shine: lump(r, v_, shine=s))
for name, metal in (("copper", "#d08850"), ("iron", "#8a9098"), ("silver", "#d8dce4")):
    add(f"item_ingot_{name}", lambda m=metal: ingot(m))
add("item_log", lambda: log_of())
add("item_plank", lambda: plank())
add("item_wolf_pelt", lambda: pelt())
add("item_woodcutter_axe", lambda: axe_of(60, wood="#a0522d"))

# Magic oddments.
for name, material, kind in (("griffon_bronze", BRONZE, "griffon"), ("fly_ebony", "#2a1e16", "insect"), ("lions_golden", GOLD, "lion"),
                             ("goats_ivory", "#efe8d0", "goat"), ("elephant_marble", "#d8d8d0", "elephant"), ("steed_obsidian", "#1a1a24", "horse"),
                             ("dog_onyx", "#2a2a2a", "dog"), ("owl_serpentine", "#4a7a5a", "owl"), ("raven_silver", SILVER, "raven")):
    add(f"item_figurine_{name}", lambda m=material, k=kind: statuette(m, k))
for name, color in (("anchor", "#7a7e88"), ("bird", "#f0f0f0"), ("fan", "#e8d040"), ("swan_boat", "#c8e0f0"), ("tree", "#4a9a3a"), ("whip", "#2a2a2a")):
    add(f"item_feather_{name}", lambda c=color: feather(c))
add("item_horseshoes_zephyr", lambda: horseshoes(SILVER, "#a0d8f8"))
add("item_horseshoes_speed", lambda: horseshoes(IRON, "#f07020"))
for name, main, border in (("3x5", "#8a2a3a", "#d8b048"), ("4x6", "#2a4a8a", "#e8c040"), ("5x7", "#2a6a4a", "#f0e0a0"), ("6x9", "#6a2a6a", "#e8a040")):
    add(f"item_carpet_{name}", lambda m=main, b=border: carpet(m, b))
for name, glass, inner in (("mind_reading", "#c8b0e8", "#8a4ad8"), ("telepathy", "#b0d8e8", "#3a8ab0"), ("true_seeing", "#f0f0e8", "#e8c040"),
                           ("orb_focus", "#a8c8e8", None), ("dragonkind", "#e8a090", "#a82a1a")):
    add(f"item_crystal_ball_{name}", lambda g=glass, i=inner: orb(g, inner=i))
add("item_cube_force", lambda: cube("#c8e8f8", "#8ab0d0"))
add("item_cubic_gate", lambda: cube("#3a3a4a", "#1a1a2a", marks="#a040e0"))
add("item_instant_fortress", lambda: cube("#4a5a6a", "#2a3a4a", size=6))
add("item_iron_bands", lambda: bands())
add("item_bowl_water_elementals", lambda: bowl_of("#2a8a8a", "#6ad0f0"))
add("item_brazier", lambda: brazier())
add("item_chime", lambda: chime())
add("item_portable_hole", lambda: hole_cloth())
add("item_well_many_worlds", lambda: hole_cloth("#1a1a3a", "#6a5aa8"))
add("item_sphere_annihilation", lambda: sphere_of())
add("item_wind_fan", lambda: fan())
add("item_wings_flying", lambda: wings_folded())
add("item_apparatus_crab", lambda: barrel(IRON, "#3a3e46", height=14, r=5))
add("item_rug_small", lambda: carpet("#a8442a", "#e0c070", length=22, r=3.0))
for name, color in (("saddle_exotic", "#6a2a4a"), ("saddle_military", "#4a3020"), ("saddle_pack", "#8a7a5a"), ("saddle_riding", "#8a5a30")):
    add(f"item_{name}", lambda c=color: saddle(c, shade(c, .7)))
add("item_bridle", lambda: bridle())

# Mounts, vehicles, ships and stabling (their icons; a toy on the ground should one be dropped).
for name, coat, kind, mane, size, blanket in (("horse_riding", "#8a5a30", "horse", "#3a2a1a", 1.0, None), ("horse_draft", "#6a4a30", "horse", "#e8dcc0", 1.15, None),
                                              ("warhorse", "#3a3a3e", "horse", "#1a1a1a", 1.1, "#a82a2a"), ("pony", "#c8a070", "horse", "#f0e0c0", .8, None),
                                              ("donkey", "#8a8a88", "donkey", "#4a4a48", .85, None), ("mule", "#7a5a40", "mule", "#3a2a1a", .95, None),
                                              ("camel", "#c8a060", "camel", None, 1.0, None), ("elephant", "#8a8a92", "elephant", None, 1.0, None),
                                              ("mastiff", "#a07040", "mastiff", None, 1.0, None)):
    add(f"item_mount_{name}", lambda c=coat, k=kind, m=mane, sz=size, b=blanket: animal(c, k, m, size=sz, blanket=b))
for name, kind, wood, trim in (("cart", "cart", WOOD, None), ("wagon", "wagon", WOOD, None), ("carriage", "carriage", "#3a2a2a", "#6a2a3a"),
                               ("chariot", "chariot", WOOD, BRONZE), ("sled", "sled", WOOD, None)):
    add(f"item_vehicle_{name}", lambda k=kind, w=wood, t=trim: vehicle(k, w, trim=t))
for name, hull, sail, stripe in (("rowboat", "#8a5a2c", None, None), ("keelboat", "#7a5030", "#e8dcc0", None), ("longship", "#6a4a2a", "#e8dcc0", "#a82a2a"),
                                 ("sailing", "#8a5a2c", "#f0ece0", None), ("galley", "#7a4a2a", "#e0c890", None), ("warship", "#5a3a22", "#e8e0d0", "#2a4a8a")):
    add(f"item_ship_{name}", lambda k=name, h=hull, s=sail or "#e8dcc0", st=stripe: ship(k, h, s, st))
add("item_stabling", lambda: hay_bale())

# Weapons of the SRD.
add("item_dagger", lambda: dagger())
add("item_club", lambda: club(30))
add("item_greatclub", lambda: club(46, head_r=4.6, band=IRON))
add("item_mace", lambda: mace(34))
add("item_morningstar", lambda: mace(38, kind="morningstar"))
add("item_flail", lambda: mace(38, kind="flail"))
add("item_sickle", lambda: sickle())
add("item_scimitar", lambda: blade(48, 4, curve=5))
add("item_rapier", lambda: blade(54, 2, cup=True))
add("item_greatsword", lambda: blade(70, 6, grip=14))
add("item_glaive", lambda: polearm(96, "glaive"), "Upright")
add("item_halberd", lambda: polearm(96, "halberd"), "Upright")
add("item_pike", lambda: polearm(120, "pike"), "Upright")
add("item_lance", lambda: polearm(100, "lance"))
add("item_trident", lambda: polearm(76, "trident"))
add("item_handaxe", lambda: axe_of(36, small=True))
add("item_greataxe", lambda: axe_of(64, double=True))
add("item_light_hammer", lambda: hammer_of(30, w=4, h=6))
add("item_warhammer", lambda: hammer_of(44, head=IRON, w=5, h=9))
add("item_maul", lambda: hammer_of(64, w=7, h=13))
add("item_war_pick", lambda: hammer_of(40, pick=True))
add("item_javelin", lambda: javelin())
add("item_darts", lambda: darts())
add("item_sling", lambda: sling())
add("item_whip", lambda: whip())
add("item_blowgun", lambda: blowgun())
add("item_net", lambda: net())
add("item_crossbow_hand", lambda: hand_crossbow())
add("item_crossbow_heavy", lambda: crossbow(60, grip=22))
add("item_longbow", lambda: bow(76, 10), "Upright")
add("item_musket", lambda: firearm(66, 46, 22))
add("item_pistol", lambda: firearm(28, 14, 6, butt=6))


GEAR.update({name: make for name, (make, _) in FAMILY_GEAR.items()})
# How the families' items are held (the gear above keeps the hold its items have).
HOLD = {name: hold for name, (_, hold) in FAMILY_GEAR.items()}


def build(name):
    """An item's mesh and how it is held: (mesh, dict(grip, axis, front))."""
    v, grip, axis, front = GEAR[name]()
    m = StaticMesh()
    v.emit(m)
    return m, dict(grip=[float(c) for c in grip], axis=[float(c) for c in axis], front=[float(c) for c in front])
