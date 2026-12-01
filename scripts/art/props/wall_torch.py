"""python3 scripts/art/props/wall_torch.py IN.glb OUT.glb HEIGHT_PX: the wall torch's model (a Meshy
model, `wall_torch_3d.glb` and its `wall_torch_out_3d.glb`) moved so that it hangs on a wall's face
the way the windows do (`windows.py`): the prop's hitbox is 32 x 12 px on the 32 px grid, its origin
the middle of the hitbox, 6 px north of its feet, and the torch's back lies on the hitbox's front
edge, 6 px south of the origin. The editor then puts it on a wall piece's south or east face
(`build::mount_on`, the agents' `place_objects`, the Build tool), and the game draws it right after
the wall piece under its hitbox's middle (`Game::supports`), gone with that piece when it is cut
down in front of the hero.

Only the mesh node's translation along z changes (the mesh, its texture and its height stay):
HEIGHT_PX is the model definition's `height` (26), which with the mesh's own height gives the
pixels per unit. Running it again on its own output changes nothing.

Put the files into the example and the starter library through the editor (`write_asset` of both
files, `upsert_def` of the prop `wall_torch` with `hitbox: [32, 12]`, `snap: 32`, then `library_send`
with `replace`) and write the starter history."""
import json
import struct
import sys

BACK_SOUTH_PX = 6.0


def main(src, dst, height_px):
    b = open(src, "rb").read()
    magic, version, _ = struct.unpack("<III", b[:12])
    assert magic == 0x46546C67, "not a .glb"
    jlen, jtype = struct.unpack("<II", b[12:20])
    assert jtype == 0x4E4F534A
    j = json.loads(b[20:20 + jlen])
    rest = b[20 + jlen:]
    mesh_node = next(n for n in j["nodes"] if "mesh" in n)
    t = mesh_node.get("translation", [0.0, 0.0, 0.0])
    pos = j["accessors"][j["meshes"][mesh_node["mesh"]]["primitives"][0]["attributes"]["POSITION"]]
    lo, hi = pos["min"], pos["max"]
    ppu = height_px / (hi[1] - lo[1])
    # The back is the mesh's least z (north); it goes BACK_SOUTH_PX south of the origin.
    t = [t[0], t[1], round(BACK_SOUTH_PX / ppu - lo[2], 6)]
    mesh_node["translation"] = t
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    out = struct.pack("<III", magic, version, 12 + 8 + len(js) + len(rest)) + struct.pack("<II", len(js), 0x4E4F534A) + js + rest
    open(dst, "wb").write(out)
    print(f"{dst}: translation {t}, back {BACK_SOUTH_PX} px south of the origin ({ppu:.1f} px a unit)")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], float(sys.argv[3]))
