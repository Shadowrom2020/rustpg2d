"""Wares: what the sellers lay out on their counters and on their stalls' tops (since 0.36.1).
A ware is one still model of a few of the kit's items (`gear.py`, the models their items have)
lying and standing on a surface, each turned a little its own way, the whole raised to the
surface's height. Its prop is scenery placed on the counter's tile (or at a stall's front edge),
so the game draws the things on the top, sorted after the counter and after whoever stands behind
it, and nobody can pick them up, point at them or bump into them.

Units are the gear's: two voxels a world pixel. A model's origin is the middle of its prop's
hitbox on the ground (x east, z south, y up); where a thing lies is given in world pixels from
that middle, and `top` is the surface's height. Every ware model stands `STAND` voxels tall (its
definition's `stand`, height `STAND / PX` px), so all of them are drawn at the gear's size; a
model whose lowest point is that high above the ground casts no ground shadow (the engine's rule
for things off the ground, as a torch on a wall), which is right for things on a table.

How a thing lies follows the engine's rule for dropped items (`how_it_lies` in `model.rs`): a long
one along the surface on its widest side, a flat one on its face, anything else standing as it
was built (+Y up, its front south)."""
import math

import numpy as np

import gear
from gear import CRUST, ball, basket
from kitlib import StaticMesh

# Voxels a world pixel (the gear's).
PX = 2
# Every ware's standing height in voxels (its model's `stand`; 32 world px).
STAND = 64
# The heights of the surfaces in world pixels: the `counter` block (`PropDef.block`: 20) and the
# market stalls' counter tops (their 3D models: 27.5 to 28.5 px).
COUNTER, STALL = 20.0, 28.0
# Things lie a quarter larger than in the hand, as items dropped on the ground are drawn
# (`LYING_SCALE` in the engine), so a loaf or a potion can be told at game size.
SCALE = 1.25
# The props' hitbox: a counter's tile (its middle is the models' origin).
HITBOX = [32.0, 32.0]

X, Y, Z = np.array([1.0, 0, 0]), np.array([0, 1.0, 0]), np.array([0, 0, 1.0])


def lies(points, axis, front):
    """The engine's `how_it_lies` for a thing held at `axis` with `front`: its kind ("long",
    "flat" or "stands"), its handle direction, its front, its side and the direction of it that
    ends up pointing up when it lies long or flat."""
    a = np.asarray(axis, float) / np.linalg.norm(axis)
    f = np.asarray(front, float) - a * np.dot(front, a)
    f /= np.linalg.norm(f)
    s = np.cross(a, f)
    rng = lambda d: float(np.ptp(points @ d))
    length, fr, side = rng(a), rng(f), rng(s)
    dims = sorted([length, fr, side])
    thinner = f if fr <= side else s
    if length > 2.0 * max(fr, side):
        return "long", a, thinner
    if dims[0] < dims[1] * 0.55:
        return "flat", a, (a if length <= fr and length <= side else thinner)
    return "stands", a, thinner


def basis_to(u_from, v_from, u_to, v_to):
    """The rotation taking the orthonormal pair (u_from, v_from) onto (u_to, v_to)."""
    a = np.stack([u_from, v_from, np.cross(u_from, v_from)], 1)
    b = np.stack([u_to, v_to, np.cross(u_to, v_to)], 1)
    return b @ a.T


def turn_y(deg):
    """A turn of `deg` degrees about the vertical."""
    t = math.radians(deg)
    c, s = math.cos(t), math.sin(t)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])


def thing(make):
    """An item's voxels and hold data: a gear model by its file's name, or a builder."""
    return gear.GEAR[make]() if isinstance(make, str) else make()


def put(mesh, make, at, turn=0.0, top=COUNTER, how=None, scale=SCALE):
    """Lays thing `make` on a surface `top` px high with its middle at `at` (x east, z south, world
    px from the model's origin), turned `turn` degrees about the vertical. `how` overrides the
    engine's rule: "stands", "flat" or "long"."""
    v, _grip, axis, front = thing(make)
    one = StaticMesh()
    v.emit(one)
    pts = np.array([p for quads in one.prims.values() for q, _, _ in quads for p in q], float)
    kind, a, up = lies(pts, axis, front)
    kind = how or kind
    if kind == "long":
        r = basis_to(a, up, X, Y)
    elif kind == "flat":
        f = np.asarray(front, float) - a * np.dot(front, a)
        r = basis_to(up, f / np.linalg.norm(f), Y, Z) if abs(np.dot(up, a)) > 0.9 else basis_to(up, a, Y, X)
    else:
        r = np.eye(3)
    r = turn_y(turn) @ r
    moved = (pts @ r.T) * scale
    lo, hi = moved.min(0), moved.max(0)
    shift = np.array([at[0] * PX - (lo[0] + hi[0]) / 2, top * PX - lo[1], at[1] * PX - (lo[2] + hi[2]) / 2])
    for color, quads in one.prims.items():
        for q, n, w in quads:
            mesh.prims.setdefault(color, []).append(([np.asarray(p, float) @ r.T * scale + shift for p in q], r @ np.asarray(n, float), w))


def rolls():
    """A low basket of bread rolls."""
    return basket(height=7, r=7.0, handle=False, content=[CRUST, "#d8a058", "#b87838"])


def torch_for_sale():
    """The kit's torch as it is sold: not burning (its rag wound round the head)."""
    v, grip, axis, front = gear.torch(48)
    for k, c in list(v.cells.items()):
        if c in (gear.FLAME, gear.GLOW):
            del v.cells[k]
    return v, grip, axis, front


def board():
    """A wooden board to serve on, two voxels thick."""
    v = gear.grid()
    for x in range(-10, 10):
        for z in range(-6, 6):
            v.set(x, 0, z, gear.WOOD_DARK)
            v.set(x, 1, z, gear.WOOD_DARK if x in (-10, 9) or z in (-6, 5) else gear.WOOD)
    return v, (0, 1, 0), (0, 1, 0), (0, 0, 1)


def apples():
    """A low basket heaped with apples."""
    v, grip, axis, front = basket(height=7, r=7.0, handle=False)
    for k, (x, z) in enumerate([(0, 0), (-3, -2), (3, -2), (-3, 2), (3, 2), (0, -4), (0, 4)]):
        ball(v, (x, 7 + (1 if k == 0 else 0), z), 2.4, "#c8302a" if k % 3 else "#d84a2a")
    return v, grip, axis, front


# Each ware: its prop's name, the surface it lies on (`snap`: 32 = on a counter's tile, placed on
# the tile grid like the counter; 0 = on a stall, placed at the stall's front edge) and its
# things: (what, where in px, turned in degrees, how it lies or None, [raised by px]).
WARES = {
    # Tilda's general store: things for the road, tools and seeds, clothes, scrolls and potions,
    # apples.
    "wares_travel": dict(name="Wares: lantern, pack and torches", top=COUNTER, snap=32, things=[
        ("lantern", (5, -7), 15, "stands"),
        ("backpack_small", (-7, -5), 25, "stands"),
        (torch_for_sale, (2, 3), 30, "long"),
        (torch_for_sale, (3, 7), 18, "long"),
        ("item_bandage", (-7, 7), 0, None),
    ]),
    "wares_tools": dict(name="Wares: tools and seeds", top=COUNTER, snap=32, things=[
        ("hammer", (-2, -6), 20, "long"),
        ("item_tongs", (4, 1), -30, "long"),
        ("item_dagger", (-6, 6), 35, "long"),
        ("item_seeds_wheat", (8, -7), 10, None),
        ("item_seeds_pumpkin", (9, 6), -15, None),
    ]),
    "wares_clothes": dict(name="Wares: tunics and caps", top=COUNTER, snap=32, things=[
        ("item_clothes_tunic_green", (-5, -5), 10, None),
        ("item_clothes_tunic_red", (-5, -4), -8, None, 2.5),
        ("item_leather_cap", (6, -5), 30, None),
        ("item_iron_helmet", (4, 6), -20, None),
    ]),
    "wares_scrolls": dict(name="Wares: scrolls and potions", top=COUNTER, snap=32, things=[
        ("item_tome_fireball", (-6, -5), 20, None),
        ("item_scroll_cure_wounds", (-4, 5), 40, "long"),
        ("item_scroll_light", (1, 8), 15, "long"),
        ("item_potion_healing", (6, -6), 0, None),
        ("item_potion_antidote", (8, 2), 25, None),
    ]),
    "wares_apples": dict(name="Wares: apples and seeds", top=COUNTER, snap=32, things=[
        (apples, (-5, -5), 0, "stands"),
        ("item_apple", (5, -6), 0, None),
        ("item_apple", (7, -2), 40, None),
        ("item_seeds_carrot", (-6, 7), 30, None),
        ("item_seeds_wheat", (4, 7), -20, None),
    ]),
    # The baker's: loaves, rolls, pies and flour.
    "wares_bread": dict(name="Wares: loaves and rolls", top=COUNTER, snap=32, things=[
        ("item_bread", (-5, -7), 15, None),
        ("item_bread", (-7, 1), -20, None),
        ("item_festival_loaf", (6, 7), 40, None),
        (rolls, (6, -5), 0, "stands"),
    ]),
    "wares_pies": dict(name="Wares: pies and flour", top=COUNTER, snap=32, things=[
        ("item_apple_pie", (-5, -5), 0, None),
        ("item_apple_pie", (-6, 6), 20, None),
        ("item_flour", (6, -5), 15, None),
        ("item_bread", (6, 6), 35, None),
    ]),
    # The apothecary's: potions and vials; herbs, mushrooms and a mortar.
    "wares_potions": dict(name="Wares: potions and vials", top=COUNTER, snap=32, things=[
        ("item_potion_healing", (-7, -6), 10, None),
        ("item_potion_healing", (-2, -8), -20, None),
        ("item_potion_antidote", (4, -6), 30, None),
        ("item_flask_alchemists_fire", (8, 3), 0, None),
        ("item_vial_antitoxin", (-6, 5), 0, None),
        ("item_vial_acid", (-1, 7), 0, None),
    ]),
    "wares_herbs": dict(name="Wares: herbs and a mortar", top=COUNTER, snap=32, things=[
        ("item_mortar", (5, -5), 0, None),
        ("item_herb_healing", (-6, -4), 25, None),
        ("item_herb_healing", (-4, 4), -10, None),
        ("item_mushroom_red_cap", (5, 5), 0, None),
        ("item_mushroom_red_cap", (9, 7), 30, None),
        ("item_bandage", (-8, 9), 0, None),
    ]),
    # The tavern's: drinks, and bread and cheese on a board with a bowl of stew and a trout.
    "wares_drinks": dict(name="Wares: ale, a jug and a bottle", top=COUNTER, snap=32, things=[
        ("item_mug_ale", (-6, -5), 20, None),
        ("item_mug_ale", (-1, -8), -35, None),
        ("item_tankard", (6, -5), 10, None),
        ("item_jug_pitcher", (5, 6), -25, None),
        ("item_bottle_glass", (-6, 6), 0, None),
    ]),
    "wares_supper": dict(name="Wares: bread and cheese, stew and trout", top=COUNTER, snap=32, things=[
        (board, (-3, -3), 15, "stands"),
        ("item_bread", (-5, -4), 25, None, 1.25),
        ("item_cheese", (0, -2), -10, None, 1.25),
        ("item_pumpkin_stew", (7, 4), 0, None),
        ("item_trout_grilled", (-4, 7), 12, "long"),
    ]),
    # On the market stalls' tops, beside what their models show already.
    "wares_fish_stall": dict(name="Wares: trout on a stall", top=STALL, snap=0, things=[
        ("item_trout", (-7, 2), 82, "long"),
        ("item_trout", (-1, 3), 97, "long"),
        ("item_trout_grilled", (6, 3), 86, "long"),
    ]),
    "wares_bread_stall": dict(name="Wares: a loaf and a pie on a stall", top=STALL, snap=0, things=[
        ("item_bread", (-6, 5), 20, None),
        ("item_apple_pie", (5, 6), 0, None),
    ]),
}


def build(wid):
    """Ware `wid`'s mesh and its 3D model's definition."""
    w = WARES[wid]
    m = StaticMesh()
    for make, at, turn, how, *lift in w["things"]:
        put(m, make, at, turn, w["top"] + (lift[0] if lift else 0.0), how)
    return m, dict(id=wid, name=w["name"] + " (3D)", file=f"models/{wid}.glb", height=STAND / PX, stand=float(STAND))


def prop(wid):
    """Ware `wid`'s prop: scenery that does nothing, walked through, drawn from its model."""
    w = WARES[wid]
    return dict(id=wid, name=w["name"], solid=False, hitbox=HITBOX, model=wid, snap=w["snap"], shadow=False)
