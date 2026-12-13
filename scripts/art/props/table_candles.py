"""python3 scripts/art/props/table_candles.py OUT_DIR

Candles to stand on a table (0.41, the tavern's middle was dark at night): the figure kit's candle
(`gear.candle`, brass dishes, cream wax) two and three at a time, laid out the way `wares.py` lays
out a ware, raised to a table's top, and their flames glowing. Writes `table_candles_3d.glb` (two
candles, a tall one and a short one: the tavern's tables) and `table_candles_three_3d.glb` (three:
a longer table, a counter) into OUT_DIR and prints their model definitions.

Units are the gear's (two voxels a world pixel). A model's origin is the middle of its prop's
hitbox on the ground; the candles stand round it on a surface `TOP` px high (the tavern table's top:
its 3D model's broad face at 18 px). Like the wares, every model stands `wares.STAND` voxels tall,
so it keeps the gear's size, and its lowest point is off the ground: it casts no ground shadow.

What glows is the flames' colour (`gear.FLAME`): its material gets an `emissiveFactor`, which the
engine reads for a model of plain colours (each colour a material, `model.rs` `emissive_of`); the
wax glows faintly. The light itself is the prop's (`light` in its definition). Needs numpy; writes
the same bytes every run.
"""
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "kit"))

import gear  # noqa: E402
import lightgear  # noqa: E402
import wares  # noqa: E402

# The tavern table's top (world px) and how much brighter than painted the flames and the wax glow.
TOP = 18.0
FLAME_GLOW = 1.0
WAX_GLOW = 0.25
WAX = "#efe6d0"


def snuffed(made):
    """The candle without its flame (the same candle put out: its wick stays)."""
    v, *rest = made
    for k, c in list(v.cells.items()):
        if c == gear.FLAME:
            del v.cells[k]
    return (v, *rest)


def tall():
    return gear.candle(wax=WAX, height=19)


def short():
    return gear.candle(wax=WAX, height=12)


def middling():
    return gear.candle(wax=WAX, height=15)


def tall_out():
    return snuffed(tall())


def short_out():
    return snuffed(short())


def middling_out():
    return snuffed(middling())


# Each model: its candles (what, where in px from the origin, turned in degrees).
MODELS = {
    "table_candles_3d": ("Candles on a table (3D)", [(tall, (-2.5, -1.0), 0), (short, (2.5, 1.5), 40)]),
    "table_candles_three_3d": ("Three candles on a table (3D)", [(tall, (-4.5, -1.0), 0), (middling, (0.5, 1.5), 30), (short, (5.0, -1.5), 70)]),
    # The same candles put out (the prop's *out* state: no flame, nothing glows).
    "table_candles_out_3d": ("Candles on a table, out (3D)", [(tall_out, (-2.5, -1.0), 0), (short_out, (2.5, 1.5), 40)]),
    "table_candles_three_out_3d": ("Three candles on a table, out (3D)", [(tall_out, (-4.5, -1.0), 0), (middling_out, (0.5, 1.5), 30), (short_out, (5.0, -1.5), 70)]),
}


def glow(path):
    """Gives the flames' material (and faintly the wax's) an emissive factor: rewrites the glb's JSON."""
    b = open(path, "rb").read()
    jl = struct.unpack("<I", b[12:16])[0]
    j = json.loads(b[20:20 + jl])
    rest = b[20 + jl:]
    lit = {gear.FLAME.lower(): FLAME_GLOW, WAX.lower(): WAX_GLOW}
    for m in j["materials"]:
        k = lit.get(m["name"].lower())
        if k:
            m["emissiveFactor"] = [round(c * k, 6) for c in m["pbrMetallicRoughness"]["baseColorFactor"][:3]]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    out = b[:12] + struct.pack("<I", len(js)) + b[16:20] + js + rest
    out = out[:8] + struct.pack("<I", len(out)) + out[12:]
    open(path, "wb").write(out)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    os.makedirs(out, exist_ok=True)
    defs = []
    for mid, (name, things) in MODELS.items():
        parts = []
        for make, at, turn in things:
            wares.put(parts, make, at, turn, TOP, "stands")
        mesh = lightgear.Light.join(parts)
        path = os.path.join(out, f"{mid}.glb")
        st = mesh.export(path)
        if "_out_" not in mid:
            glow(path)
        defs.append(dict(id=mid, name=name, file=f"models/{mid}.glb", height=wares.STAND / wares.PX, stand=float(wares.STAND)))
        print(f"{path}: {st['vertices']} vertices, {st['triangles']} triangles, colours {st['colors']}")
    print(json.dumps(defs, indent=1))


if __name__ == "__main__":
    main()
