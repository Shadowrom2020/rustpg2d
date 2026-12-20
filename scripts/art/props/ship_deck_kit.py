"""The ship's deck kit: a cog (one mast, a stern castle), a two-master (hull, walkable quarterdeck and forecastle, stairs as
ramp props, two masts, the near rail as pieces of its own) and the fittings every ship can take (hatch, wheel, deck
lantern), built on `ship_kit.py` (loaded as a module: its helpers, hull generator and texture atlas are used as they
are). The pieces are modules of a ship that stands on a flat sea map:

  blender -b --factory-startup -P scripts/art/props/ship_deck_kit.py -- example_project/materials/painted/plank_deck.png OUT_DIR [MODEL...]

Writes `ship_kit_atlas.png` and every model (`MODEL` names a few: `cog_hull_3d`), printing each one's height (the
`height` of its model definition). Every piece's origin is the middle of its footprint, heights are over the water (as the
kit's: main deck 24). The same bytes each run."""
import importlib.util
import math
import os
import sys

import numpy as np

spec = importlib.util.spec_from_file_location("ship_kit", os.path.join(os.path.dirname(os.path.abspath(__file__)), "ship_kit.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
bpy = K.bpy
DECK, HULL, PAINT, DARK, MAST, SAIL, ROPE = K.DECK, K.HULL, K.PAINT, K.DARK, K.MAST, K.SAIL, K.ROPE
DT = 24.0  # main deck
QD_TOP = 42.0  # quarterdeck
FC_TOP = 36.0  # forecastle
CASTLE_TOP = 52.0  # the cog's stern castle, walked on
COG_CASTLE = 128.0  # its length (four tiles, from the transom to the open deck)

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def set_hull(x0, length, castle, beam):
    """Sets the kit's globals for a hull whose open deck (the footprint) runs from x0 for `length` (hull coordinates);
    `castle`: the stern castle (a raised deck of its own, [`piece_castle`]) ends at x0 and is COG_CASTLE long."""
    K.BEAM = beam
    if castle:
        K.CASTLE_X = x0
        K.STERN_X = K.CASTLE_X - COG_CASTLE
    else:
        K.STERN_X = x0 - 20.0
        K.CASTLE_X = K.STERN_X - 1.0
    K.BOW_X = x0 + length + 106.0
    K.GANGWAY = (1e6, 1e6 + 1)


def shift_all(b, dx, dy=0.0, dz=0.0):
    for v in b.bm.verts:
        v.co.x -= dx
        v.co.y -= -dy
        v.co.z -= dz


SKIP_SOUTH = [None]  # (lo, hi) hull x range whose south rail is left to separate pieces


def bulwark2(b):
    """The kit's rail round the ship, without a gap for a gangplank."""
    xs = [K.station_x(i) for i in range(K.STATIONS + 1)]
    for side in (-1, 1):
        for i in range(K.STATIONS):
            xa, xc = xs[i], xs[i + 1]
            if side > 0 and SKIP_SOUTH[0] and xa >= SKIP_SOUTH[0][0] - 1e-6 and xc <= SKIP_SOUTH[0][1] + 1e-6:
                continue
            ba, bc = K.half_breadth(xa), K.half_breadth(xc)
            za, zc = K.sheer(xa), K.sheer(xc)
            outer = [(xa, side * ba, za), (xc, side * bc, zc), (xc, side * bc, zc + K.RAIL), (xa, side * ba, za + K.RAIL)]
            inner = [(xa, side * (ba - 3.0), za), (xa, side * (ba - 3.0), za + K.RAIL), (xc, side * (bc - 3.0), zc + K.RAIL), (xc, side * (bc - 3.0), zc)]
            uo = [(xa, 0), (xc, 0), (xc, K.RAIL), (xa, K.RAIL)]
            ui = [(xa, 0), (xa, K.RAIL), (xc, K.RAIL), (xc, 0)]
            if side < 0:
                outer, uo, inner, ui = outer[::-1], uo[::-1], inner[::-1], ui[::-1]
            b.face(outer, uo, HULL, (0, side, 0))
            b.face(inner, ui, HULL, (0, -side, 0))
            top = [(xa, side * (ba + 0.8), za + K.RAIL), (xc, side * (bc + 0.8), zc + K.RAIL), (xc, side * (bc - 3.8), zc + K.RAIL + 1.2), (xa, side * (ba - 3.8), za + K.RAIL + 1.2)]
            ut = [(xa, 0), (xc, 0), (xc, 4.6), (xa, 4.6)]
            if side < 0:
                top, ut = top[::-1], ut[::-1]
            b.face(top, ut, DARK, (0, 0, 1))
            if i % 3 == 0 and ba > 8:
                yy = side * (ba - 4.5)
                b.box((xa - 1.5, yy - 1.5, za), (xa + 1.5, yy + 1.5, za + K.RAIL + 0.6), DARK, grain="z")
    x = K.STERN_X
    bb = K.half_breadth(x)
    b.box((x - 1.0, -bb, K.sheer(x)), (x + 3.0, bb, K.sheer(x) + K.RAIL), HULL, grain="y")


def fittings2(b, rudder=True):
    """Bowsprit and its post, the rudder, the painted strake (the kit's, without hatch and capstan)."""
    bx = K.BOW_X - 6.0
    b.beam((bx - 40.0, 0.0, K.sheer(bx) + 2.0), (K.BOW_X + 70.0, 0.0, K.sheer(bx) + 26.0), 3.4, MAST)
    b.box((K.BOW_X - 46.0, -6.0, K.sheer(K.BOW_X - 46.0)), (K.BOW_X - 34.0, 6.0, K.sheer(K.BOW_X - 46.0) + 10.0), DARK, grain="z")
    if rudder:
        b.box((K.STERN_X - 7.0, -3.0, K.KEEL), (K.STERN_X - 1.0, 3.0, K.sheer(K.STERN_X) - 4.0), DARK, grain="z")
    for side in (-1, 1):
        for i in range(K.STATIONS):
            xa, xc = K.station_x(i), K.station_x(i + 1)
            ya, za = K.section(xa, 0.62)
            yc, zc = K.section(xc, 0.62)
            pts = [(xa, side * (ya + 0.4), za), (xc, side * (yc + 0.4), zc), (xc, side * (yc + 0.6), zc + 2.2), (xa, side * (ya + 0.6), za + 2.2)]
            uvs = [(xa, 0), (xc, 0), (xc, 2.2), (xa, 2.2)]
            if side < 0:
                pts, uvs = pts[::-1], uvs[::-1]
            b.face(pts, uvs, PAINT, (0, side, 0))


def piece_hull(x0, length, castle, beam, skip=None):
    def f(b):
        set_hull(x0, length, castle, beam)
        SKIP_SOUTH[0] = skip
        K.hull_sides(b)
        K.deck(b)
        bulwark2(b)
        fittings2(b)
        shift_all(b, x0 + length / 2.0)
    return f


# ---- raised decks ----

def raised(b, xa, xb, top, front_door=None, front_x=None, rail_gap=None, wall_front=True, rail_sides=True, rail_back=True, windows=True, south_rail=True,
           front_windows=(-14.0, 14.0, 44.0), stern_wall=False, side_windows=(), stern_windows=()):
    """A raised deck between hull x xa..xb (the full inner width of the hull), its top at `top`: planks along the ship,
    the hull's sides carried up to it, a front wall (east) with a door, and a rail round its edge (a gap in the front
    rail where the stairs come up). `stern_wall`: the transom carried up to it too (xa at the stern); `side_windows`
    (hull x) and `stern_windows` (hull y): windows in the walls carried up, only where they lie on a wall high enough."""
    wall_h = top - DT
    win_lo, win_hi = DT + max(4.0, wall_h * 0.3), top - 4.0  # a window lies inside the front wall
    door_h = min(27.0, wall_h - 3.0)
    step = 16.0
    xs = list(np.arange(xa, xb, step)) + [xb]
    for i in range(len(xs) - 1):
        x0, x1 = xs[i], xs[i + 1]
        h0, h1 = K.half_breadth(x0) - 1.0, K.half_breadth(x1) - 1.0
        width = 6.0
        n = int(2 * min(h0, h1) / width) + 1
        for j in range(n):
            y0, y1 = -min(h0, h1) + j * width + 0.25, min(-min(h0, h1) + (j + 1) * width - 0.25, min(h0, h1))
            if y1 <= y0:
                continue
            across = (j * 7.3) % 28.0
            b.face([(x0, y1, top), (x1, y1, top), (x1, y0, top), (x0, y0, top)], [(x0, across + y1 - y0), (x1, across + y1 - y0), (x1, across), (x0, across)], DECK, (0, 0, 1))
    # the sides carried up from the rail's top to the deck
    for side in (-1, 1):
        for i in range(len(xs) - 1):
            x0, x1 = xs[i], xs[i + 1]
            y0, y1 = side * (K.half_breadth(x0) + 0.3), side * (K.half_breadth(x1) + 0.3)
            z0, z1 = K.sheer(x0) + K.RAIL, K.sheer(x1) + K.RAIL
            pts = [(x0, y0, z0 - 1), (x1, y1, z1 - 1), (x1, y1, top), (x0, y0, top)]
            uvs = [(x0, 0), (x1, 0), (x1, top - z1), (x0, top - z0)]
            if side < 0:
                pts, uvs = pts[::-1], uvs[::-1]
            b.face(pts, uvs, HULL, (0, side, 0))
        # windows in the side walls: on the wall's face, between the rail's top and the deck's edge
        for wx in side_windows:
            lo, hi = K.sheer(wx) + K.RAIL + 2.0, top - 3.0
            if not (xa + 10.0 <= wx <= xb - 10.0) or hi - lo < 6.0:
                continue
            yb = side * (K.half_breadth(wx) + 0.3)
            b.box((wx - 6.0, yb - 1.0, lo), (wx + 6.0, yb + 1.0, hi), PAINT, grain="x")
            b.box((wx - 4.5, yb - 1.6, lo + 1.5), (wx + 4.5, yb + 1.6, hi - 1.5), ROPE, grain="x")
    if stern_wall:
        bs = K.half_breadth(xa) + 0.3
        zs = K.sheer(xa) + K.RAIL - 1.0
        b.face([(xa, bs, zs), (xa, -bs, zs), (xa, -bs, top), (xa, bs, top)], [(bs, 0), (-bs, 0), (-bs, top - zs), (bs, top - zs)], HULL, (-1, 0, 0))
        lo, hi = zs + 2.0, top - 3.0
        for y in stern_windows:
            if abs(y) + 7.0 > bs - 3.0 or hi - lo < 6.0:
                continue
            b.box((xa - 1.0, y - 6.0, lo), (xa + 0.6, y + 6.0, hi), PAINT, grain="y")
            b.box((xa - 1.6, y - 4.5, lo + 1.5), (xa + 0.2, y + 4.5, hi - 1.5), ROPE, grain="y")
    # the front wall (faces east)
    hb = K.half_breadth(xb) - 1.0
    if wall_front:
        b.box((xb - 2.0, -hb, DT - 1.0), (xb + 0.5, hb, top), HULL, grain="y")
        b.box((xb - 2.5, -hb - 0.5, top - 3.0), (xb + 2.0, hb + 0.5, top + 0.4), PAINT, grain="y")
        if front_door is not None:
            yc = front_door
            b.box((xb + 0.4, yc - 9.0, DT), (xb + 1.6, yc + 9.0, DT + door_h), DARK, grain="z")
            b.box((xb + 0.4, yc - 11.0, DT + door_h), (xb + 2.2, yc + 11.0, DT + door_h + 2.0), PAINT, grain="y")
            b.box((xb + 0.4, yc - 11.0, DT), (xb + 2.2, yc - 9.0, DT + door_h + 2.0), PAINT, grain="z")
            b.box((xb + 0.4, yc + 9.0, DT), (xb + 2.2, yc + 11.0, DT + door_h + 2.0), PAINT, grain="z")
            b.box((xb + 1.6, yc + 5.0, DT + door_h * 0.45), (xb + 2.6, yc + 7.0, DT + door_h * 0.45 + 2.0), ROPE, grain="y")  # a latch
        if windows and win_hi - win_lo >= 6.0:
            for y in front_windows:
                if front_door is not None and abs(y - front_door) < 24:
                    continue
                if abs(y) + 8.0 > hb:  # (it would stick out past the wall's end)
                    continue
                b.box((xb + 0.4, y - 7.0, win_lo), (xb + 1.6, y + 7.0, win_hi), PAINT, grain="y")
                b.box((xb + 0.4, y - 5.0, win_lo + 2.0), (xb + 2.0, y + 5.0, win_hi - 2.0), ROPE, grain="y")
    # the rail on top
    rh = 13.0
    def post(x, y):
        b.box((x - 1.4, y - 1.4, top), (x + 1.4, y + 1.4, top + rh), DARK, grain="z")
    if rail_sides:
        for side in (-1, 1):
            if side > 0 and not south_rail:
                continue
            for x in np.arange(xa + 4.0, xb, 18.0):
                post(x, side * (K.half_breadth(x) - 4.0))
            for i in range(len(xs) - 1):
                x0, x1 = xs[i], xs[i + 1]
                y0, y1 = side * (K.half_breadth(x0) - 4.0), side * (K.half_breadth(x1) - 4.0)
                b.beam((x0, y0, top + rh), (x1, y1, top + rh), 1.7, DARK, sides=4)
    if rail_back:
        hbk = K.half_breadth(xa) - 4.0
        for y in np.arange(-hbk + 2.0, hbk, 16.0):
            post(xa + 3.0, y)
        b.beam((xa + 3.0, -hbk, top + rh), (xa + 3.0, hbk, top + rh), 1.7, DARK, sides=4)
    # the front rail with a gap for the stairs
    yb = hb - 3.0
    ys = [y for y in np.arange(-yb, yb + 0.1, 16.0)]
    for y in ys:
        if rail_gap and rail_gap[0] - 1 < y < rail_gap[1] + 1:
            continue
        post(xb - 3.0, y)
    segs = [(-yb, yb)] if not rail_gap else [(-yb, rail_gap[0]), (rail_gap[1], yb)]
    for (ya, yb2) in segs:
        b.beam((xb - 3.0, ya, top + rh), (xb - 3.0, yb2, top + rh), 1.7, DARK, sides=4)
    if rail_gap:
        for y in rail_gap:
            b.box((xb - 4.5, y - 2.0, top), (xb - 1.5, y + 2.0, top + rh + 3.0), DARK, grain="z")


def piece_quarterdeck(x0, length, beam, door_y=-48.0, south_rail=True):
    """Footprint 160 x 128 (hull x0..x0+160): the stern's raised deck, door in the front wall, stairs gap between y -32..32."""
    def f(b):
        set_hull(x0, length, False, beam)
        raised(b, x0 - 20.0 + 1.0, x0 + 160.0, QD_TOP, front_door=door_y, rail_gap=(-32.0, 32.0), south_rail=south_rail)
        shift_all(b, x0 + 80.0)
    return f


def piece_forecastle(fx0, x0, length, beam, south_rail=True):
    """Footprint 96 x 128 in the bow (the full beam: its deck covers it, so whoever stands on any of its four rows stands
    on its top), the rail round it."""
    def f(b):
        set_hull(x0, length, False, beam)
        raised(b, fx0, fx0 + 96.0, FC_TOP, front_door=None, rail_gap=None, wall_front=True, rail_back=False, windows=False, south_rail=south_rail)
        shift_all(b, fx0 + 48.0)
    return f


def piece_castle(x0, length, beam, door_y=0.0, rail_gap=(-46.0, -14.0)):
    """The cog's stern castle, walked on: footprint COG_CASTLE x 96 (hull x x0-COG_CASTLE..x0), its top CASTLE_TOP, a
    door and a window in its front wall, windows in its sides and astern, its rail round it but the near (south) one
    (pieces of their own) with a gap in the front rail where the stairs come up (the north row)."""
    def f(b):
        set_hull(x0, length, True, beam)
        raised(b, K.STERN_X + 1.0, x0, CASTLE_TOP, front_door=door_y, rail_gap=rail_gap, south_rail=False, front_windows=(32.0,),
               stern_wall=True, side_windows=(K.STERN_X + 40.0, K.STERN_X + 88.0), stern_windows=(-18.0, 18.0))
        shift_all(b, x0 - COG_CASTLE / 2.0)
    return f


MID_Y = 60.0  # the rail pieces' footprint sits this far south of the ship's middle line: it must lie inside the hull prop's
# hitbox (half its depth is 64 for the two-master, 48 for the cog: 40 there), or the deck does not lift the piece to its height


def piece_rail_hull(xlo, xhi, x0, length, castle, beam, mid_y=MID_Y):
    """The south bulwark between hull x xlo..xhi as a piece of its own (a see-through cover of its own, so the hero
    behind it fades it and not the whole ship): origin at the middle of its footprint, z 0 = the main deck."""
    def f(b):
        set_hull(x0, length, castle, beam)
        n = max(2, int((xhi - xlo) / 8.0))
        xs = [xlo + (xhi - xlo) * i / n for i in range(n + 1)]
        side = 1
        for i in range(n):
            xa, xc = xs[i], xs[i + 1]
            ba, bc = K.half_breadth(xa), K.half_breadth(xc)
            za, zc = K.sheer(xa), K.sheer(xc)
            outer = [(xa, side * ba, za), (xc, side * bc, zc), (xc, side * bc, zc + K.RAIL), (xa, side * ba, za + K.RAIL)]
            inner = [(xa, side * (ba - 3.0), za), (xa, side * (ba - 3.0), za + K.RAIL), (xc, side * (bc - 3.0), zc + K.RAIL), (xc, side * (bc - 3.0), zc)]
            uo = [(xa, 0), (xc, 0), (xc, K.RAIL), (xa, K.RAIL)]
            ui = [(xa, 0), (xa, K.RAIL), (xc, K.RAIL), (xc, 0)]
            b.face(outer, uo, HULL, (0, side, 0))
            b.face(inner, ui, HULL, (0, -side, 0))
            top = [(xa, side * (ba + 0.8), za + K.RAIL), (xc, side * (bc + 0.8), zc + K.RAIL), (xc, side * (bc - 3.8), zc + K.RAIL + 1.2), (xa, side * (ba - 3.8), za + K.RAIL + 1.2)]
            b.face(top, [(xa, 0), (xc, 0), (xc, 4.6), (xa, 4.6)], DARK, (0, 0, 1))
            if i % 3 == 0 and ba > 8:
                yy = side * (ba - 4.5)
                b.box((xa - 1.5, yy - 1.5, za), (xa + 1.5, yy + 1.5, za + K.RAIL + 0.6), DARK, grain="z")
        shift_all(b, (xlo + xhi) / 2.0, mid_y, DT)
    return f


def piece_rail_top(xlo, xhi, x0, length, beam, top, base=None, castle=False, mid_y=MID_Y):
    """The south rail on a raised deck (posts and a cap rail) between hull x xlo..xhi, z 0 = that deck's top."""
    def f(b):
        set_hull(x0, length, castle, beam)
        rh = 13.0
        for x in np.arange(xlo + 2.0, xhi, 18.0):
            y = K.half_breadth(x) - 4.0
            b.box((x - 1.4, y - 1.4, top), (x + 1.4, y + 1.4, top + rh), DARK, grain="z")
        n = max(2, int((xhi - xlo) / 16.0))
        for i in range(n):
            xa, xc = xlo + (xhi - xlo) * i / n, xlo + (xhi - xlo) * (i + 1) / n
            b.beam((xa, K.half_breadth(xa) - 4.0, top + rh), (xc, K.half_breadth(xc) - 4.0, top + rh), 1.7, DARK, sides=4)
        shift_all(b, (xlo + xhi) / 2.0, mid_y, top if base is None else base)
    return f


def piece_stairs(top, run, width, toward):
    """A companion ladder of steps that rises from the main deck to `top` along `run` px, as the ramp prop's profile
    (max of the deck and top*t) shows it: built facing south (the high end south, y +), width across x."""
    def f(b):
        # In game coordinates the footprint is width (x) by run (y), centred; high end at +y.
        t0 = DT / top  # where the ramp's height passes the deck's
        steps = 6
        y_lo = -run / 2.0 + run * t0
        y_hi = run / 2.0
        w = width / 2.0
        for k in range(steps):
            ya = y_lo + (y_hi - y_lo) * k / steps
            yb = y_lo + (y_hi - y_lo) * (k + 1) / steps
            z = DT + (top - DT) * (k + 1) / steps
            b.box((-w, ya, DT - 1.0), (w, yb, z), DECK, grain="x")
            b.box((-w, ya - 0.2, z - 0.8), (w, ya + 1.2, z + 0.4), DARK, grain="x")  # nosing
        # side rails: a stringer and a handrail on each side
        for sx in (-w - 1.0, w + 1.0):
            b.box((sx - 1.0, y_lo, DT - 1.0), (sx + 1.0, y_hi, DT + 2.0), DARK, grain="y")
            b.beam((sx, y_lo, DT + 16.0), (sx, y_hi, top + 16.0), 1.0, ROPE, sides=4)
            b.box((sx - 1.0, y_lo, DT), (sx + 1.0, y_lo + 2.0, DT + 16.0), DARK, grain="z")
            b.box((sx - 1.0, y_hi - 2.0, top), (sx + 1.0, y_hi, top + 16.0), DARK, grain="z")
    return f


def piece_hatch(b):
    """A hatch cover on its coaming, a tile square (32 x 32 footprint, the prop's hitbox: its middle, the model's
    origin, is the middle of the tile it stands on), lying on the deck (its foot at 0: lifted by the deck under it)."""
    w = 14.0
    b.box((-w, -w, 0.0), (w, w, 6.0), DARK)
    for x in np.arange(-w + 3.5, w - 2.0, 7.0):
        b.box((x - 2.8, -w + 3.0, 6.0), (x + 2.8, w - 3.0, 7.5), DECK, grain="y")
    b.box((-w + 2.0, -3.0, 7.0), (w - 2.0, 3.0, 9.0), DARK, grain="x")
    b.beam((0.0, 0.0, 9.0), (0.0, 0.0, 10.5), 4.0, ROPE, sides=8)  # a ring's boss
    for sx in (-1, 1):
        b.box((sx * (w - 4.0) - 1.5, -w + 1.0, 7.0), (sx * (w - 4.0) + 1.5, w - 1.0, 8.0), PAINT, grain="y")


def piece_wheel(b):
    """The helm: a stand with a wheel, 32 x 32 footprint, 52 high, the bow to the east (as the hulls): the wheel
    stands across the ship on the stand's after (west) side, where the helmsman stands, looking toward the bow."""
    b.box((-5.0, -8.0, 0.0), (5.0, 8.0, 14.0), DARK, grain="z")  # the binnacle
    b.beam((0.0, 0.0, 14.0), (0.0, 0.0, 24.0), 2.2, MAST, sides=6)
    # the wheel stands across the ship: a rim in the y/z plane at x = -4, the axle running forward into the stand
    r, cz, x = 15.0, 32.0, -4.0
    n = 12
    for k in range(n):
        a0, a1 = 2 * math.pi * k / n, 2 * math.pi * (k + 1) / n
        b.beam((x, r * math.cos(a0), cz + r * math.sin(a0)), (x, r * math.cos(a1), cz + r * math.sin(a1)), 1.7, MAST, sides=5)
    for k in range(8):
        a = 2 * math.pi * k / 8
        b.beam((x, 0.0, cz), (x, (r + 5.0) * math.cos(a), cz + (r + 5.0) * math.sin(a)), 1.1, MAST, sides=4)
    b.beam((x - 3.0, 0.0, cz), (x + 6.0, 0.0, cz), 3.0, DARK, sides=8)


def piece_lantern(b):
    """A ship's lantern on a short post: 12 x 12 footprint, 40 high (the light sits in its cage)."""
    b.beam((0.0, 0.0, 0.0), (0.0, 0.0, 22.0), 1.8, DARK, sides=6)
    b.box((-3.5, -3.5, 22.0), (3.5, 3.5, 24.0), DARK)
    for (sx, sy) in ((-3, -3), (3, -3), (-3, 3), (3, 3)):
        b.box((sx - 0.6, sy - 0.6, 24.0), (sx + 0.6, sy + 0.6, 34.0), DARK, grain="z")
    b.box((-2.6, -2.6, 25.0), (2.6, 2.6, 33.0), SAIL)  # the glow body (pale canvas: reads as lit glass)
    b.box((-4.5, -4.5, 34.0), (4.5, 4.5, 35.2), DARK)
    b.beam((0.0, 0.0, 35.2), (0.0, 0.0, 39.0), 1.4, DARK, sides=4)
    b.beam((0.0, -2.0, 38.0), (0.0, 2.0, 38.0), 0.8, DARK, sides=4)


# ---- masts, parametrised ----

def mast_param(h, yard_half, shroud, sail_foot, set_sail, yard_z=None, belly=14.0):
    yard_z = yard_z or h * 0.76
    def f(b):
        b.beam((0.0, 0.0, -2.0), (0.0, 0.0, h - 30.0), 5.0, MAST, sides=8)
        b.beam((0.0, 0.0, h - 34.0), (0.0, 0.0, h), 3.4, MAST, sides=8)
        b.box((-9.0, -9.0, h - 36.0), (9.0, 9.0, h - 33.0), DARK)
        b.box((-2.5, -2.5, h), (2.5, 2.5, h + 3.0), DARK)
        b.face([(0.0, 0.0, h - 4.0), (0.0, 0.0, h - 12.0), (26.0, 3.0, h - 9.0)], [(0, 0), (0, 8), (26, 4)], PAINT, (0, 1, 0))
        b.beam((0.0, -yard_half, yard_z), (0.0, yard_half, yard_z), 2.6, MAST, sides=6)
        for side in (-1, 1):
            for dx in (-26.0, -9.0, 8.0):
                b.beam((0.0, side * 4.0, h - 36.0), (dx, side * shroud, 12.0), 0.7, ROPE, sides=4)
            for z in np.arange(26.0, h - 50.0, 14.0):
                f_ = (z - 12.0) / (h - 36.0 - 12.0)
                y = side * (shroud + (4.0 - shroud) * f_)
                b.beam((-26.0 + 26.0 * f_, y, z), (8.0 - 8.0 * f_, y, z), 0.5, ROPE, sides=3)
            b.beam((0.0, 0.0, h - 2.0), (0.0, side * (yard_half - 4.0), yard_z + 2.0), 0.5, ROPE, sides=3)
        if not set_sail:
            b.beam((2.5, -yard_half + 6.0, yard_z - 3.0), (2.5, yard_half - 6.0, yard_z - 3.0), 4.6, SAIL, sides=8)
            for y in np.arange(-yard_half + 14.0, yard_half - 8.0, 18.0):
                b.beam((2.5, y - 1.0, yard_z - 3.0), (2.5, y + 1.0, yard_z - 3.0), 5.2, ROPE, sides=8)
        else:
            top, foot = yard_z - 2.0, sail_foot
            rows, cols = 12, 14
            def pt(r, c):
                f_ = r / rows
                w = yard_half - 4.0 + 8.0 * f_
                y = -w + 2 * w * c / cols
                z = top + (foot - top) * f_
                bel = belly * math.sin(math.pi * f_) ** 0.9 * (1 - (2 * c / cols - 1) ** 2) ** 0.7
                return (4.0 + bel, y, z)
            for r in range(rows):
                for c in range(cols):
                    p00, p01, p11, p10 = pt(r, c), pt(r, c + 1), pt(r + 1, c + 1), pt(r + 1, c)
                    v0 = (top - p00[2]) % 44.0
                    uvs = [(p[1] + yard_half, v0 + (top - p[2]) - (top - p00[2])) for p in (p00, p01, p11, p10)]
                    b.face([p00, p01, p11, p10], uvs, SAIL, (1, 0, 0))
            for side in (-1, 1):
                b.beam(pt(rows, 0 if side < 0 else cols), (-8.0, side * (shroud + 2.0), 14.0), 0.7, ROPE, sides=4)
    return f


RAILS_MAIN = [(-96.0, -32.0), (-32.0, 32.0), (32.0, 96.0), (96.0, 128.0)]
RAILS_CASTLE = [(-228.0, -164.0), (-164.0, -100.0)]
RAILS_COG = [(-100.0, -36.0), (-36.0, 28.0), (28.0, 92.0), (92.0, 156.0)]
RAILS_AFT = [(-275.0, -176.0), (-176.0, -96.0)]
RAILS_FORE = [(128.0, 224.0)]
PIECES = {
    # the cog: 8 tiles x 3, a stern castle that is scenery only
    # (its near (south) rail along the open deck is left out too: pieces of their own below, as the two-master's: a foe
    # standing at the south edge would fade the whole hull otherwise)
    "cog_hull_3d": piece_hull(-100.0, 256.0, True, 56.0, skip=(-100.0, 156.0)),
    # its stern castle, walked on (52 px), and the stairs up to it from the main deck's north row
    "cog_castle_3d": piece_castle(-100.0, 256.0, 56.0),
    "cog_stairs_3d": piece_stairs(CASTLE_TOP, 64.0, 32.0, "west"),
    "cog_mast_3d": mast_param(185.0, 60.0, 50.0, 56.0, False),
    "cog_mast_set_3d": mast_param(185.0, 60.0, 50.0, 56.0, True),
    # the two-master: 16 tiles x 4; the hull's near (south) rail along the open deck is left out (pieces of its own below)
    "two_master_hull_3d": piece_hull(-256.0, 512.0, False, 74.0, skip=(-96.0, 128.0)),
    "two_master_quarterdeck_3d": piece_quarterdeck(-256.0, 512.0, 74.0, south_rail=False),
    "two_master_forecastle_3d": piece_forecastle(128.0, -256.0, 512.0, 74.0, south_rail=False),
    "two_master_stairs_aft_3d": piece_stairs(QD_TOP, 64.0, 64.0, "west"),
    "two_master_stairs_fore_3d": piece_stairs(FC_TOP, 64.0, 32.0, "east"),
    "two_master_main_mast_3d": mast_param(230.0, 76.0, 66.0, 50.0, False),
    "two_master_main_mast_set_3d": mast_param(230.0, 76.0, 66.0, 50.0, True),
    "two_master_fore_mast_3d": mast_param(190.0, 62.0, 66.0, 56.0, False),
    "two_master_fore_mast_set_3d": mast_param(190.0, 62.0, 66.0, 56.0, True),
    # the fittings every ship takes
    "deck_hatch_3d": piece_hatch,
    "ship_wheel_3d": piece_wheel,
    "deck_lantern_3d": piece_lantern,
}


for k, (lo, hi) in enumerate(RAILS_CASTLE):
    PIECES["cog_castle_rail%d_3d" % k] = piece_rail_top(lo, hi, -100.0, 256.0, 56.0, CASTLE_TOP, castle=True, mid_y=40.0)
for k, (lo, hi) in enumerate(RAILS_COG):
    PIECES["cog_rail%d_3d" % k] = piece_rail_hull(lo, hi, -100.0, 256.0, True, 56.0, mid_y=40.0)
for k, (lo, hi) in enumerate(RAILS_MAIN):
    PIECES["two_master_rail_main%d_3d" % k] = piece_rail_hull(lo, hi, -256.0, 512.0, False, 74.0)
for k, (lo, hi) in enumerate(RAILS_AFT):
    PIECES["two_master_rail_aft%d_3d" % k] = piece_rail_top(lo, hi, -256.0, 512.0, 74.0, QD_TOP)
for k, (lo, hi) in enumerate(RAILS_FORE):
    PIECES["two_master_rail_fore%d_3d" % k] = piece_rail_top(lo, hi, -256.0, 512.0, 74.0, FC_TOP)


def deck_tiles(x0, length, castle, beam, rows, cols, margin=4.5, ahead=12.0):
    """The tiles of a hull's deck to paint walkable, as (column, row) from the footprint's north-west tile (columns
    `cols`, a range that may start astern of the footprint, rows 0..rows): a tile whose middle, 10 px of a body
    round it and `margin` more, lies inside the hull's half breadth both at its middle and `ahead` px toward the bow
    (the bow narrows fast: a tile measured at its middle alone lets the hero stand in the bow's rail). Leave out the
    tiles past a raised deck's front wall and those beside a raised deck's edge but where its stairs land."""
    set_hull(x0, length, castle, beam)
    out = []
    for r in range(rows):
        cy = (r + 0.5) * 32.0 - rows * 16.0
        for c in cols:
            hx = x0 + (c + 0.5) * 32.0
            if abs(cy) + 10.0 <= min(K.half_breadth(hx), K.half_breadth(hx + ahead)) - margin:
                out.append((c, r))
    return out


def main(plank_png, out_dir):
    os.makedirs(out_dir, exist_ok=True)
    atlas_png = os.path.join(out_dir, "ship_kit_atlas.png")
    only = argv[2:]
    for name, fn in PIECES.items():
        if only and name not in only:
            continue
        bpy.ops.wm.read_factory_settings(use_empty=True)
        K.rng_state[0] = 4242 + sum(map(ord, name))
        atlas = K.make_atlas(plank_png, atlas_png)
        b = K.Builder()
        fn(b)
        ob = b.finish(name, K.material(atlas))
        bpy.ops.object.select_all(action="DESELECT")
        ob.select_set(True)
        path = os.path.join(out_dir, name + ".glb")
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_apply=True,
                                  export_image_format="JPEG", export_jpeg_quality=86, export_tangents=False)
        zs = [v.co.z for v in ob.data.vertices]
        print(f"[deck-kit] {name} height {max(zs) - min(zs):.1f} z {min(zs):.1f}..{max(zs):.1f} tris {sum(len(p.vertices) - 2 for p in ob.data.polygons)}")


if argv[:1] == ["--tiles"]:
    # the walkable tiles of the kit's hulls (no models written)
    for name, args in (("cog", (-100.0, 256.0, True, 56.0, 3, range(-4, 9))), ("two_master", (-256.0, 512.0, False, 74.0, 4, range(0, 19)))):
        print("[deck-kit] tiles %s %s" % (name, " ".join("%d,%d" % t for t in deck_tiles(*args))))
elif len(argv) >= 2:
    main(argv[0], argv[1])
else:
    print(__doc__)
