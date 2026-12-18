"""The town wall kit: a stretch of a town's wall with a wall walk behind its battlements, a square wall tower, a
gatehouse with an arched way through and a stone stair up to the wall walk, built in Blender from blocks of the
*Grey ashlar* wall picture the building props use (`textures/buildings/wall_ashlar_grey.png`).

  blender -b --factory-startup -P scripts/art/props/town_wall_kit.py -- WALL_ASHLAR_GREY.png OUT_DIR

Writes the models `town_wall_3d.glb` (its battlements to the north), `town_wall_back_3d.glb` (the same turned: its
battlements to the south), `town_wall_tower_3d.glb`, `town_gatehouse_3d.glb` and `town_wall_stairs_3d.glb`, and prints
each model's height (the `height` of its model definition: one model unit is one world pixel). The same bytes each
run.

Units: world pixels (a tile 32). Each piece's origin is the middle of its footprint on the ground; x east, y south
(game), h up; in the file x east, y up, z south, as a prop facing down shows its model.

- The wall: 4 tiles long, 3 tiles thick (128 x 96), its wall walk 64 px up between a battlemented parapet on the
  outer side (merlons to 88) and a low one on the inner side (72). Its prop is walked on (`walk_on` Flat 64) and not
  solid; its footprint is the wall walk alone (128 x 32, the middle row: the model reaches a tile past it on either
  side), and the map makes the outer and inner rows of tiles solid. Placed mirrored
  (`flip`) it runs north to south, its battlements to the west; `town_wall_back` mirrored has them to the east.
- The tower: 4 x 4 tiles, 136 px high with battlements, a band of string course, arrow slits.
- The gatehouse: 8 tiles long and 4 thick (256 x 128): two towers 3 tiles wide and between them a way through 2 tiles
  wide under a round arch 72 px high (a gate prop stands in it); battlements over all at 128.
- The stair: 1 tile wide and 4 long (32 x 128), rising from the ground at its back (north) to 64 at its front (south):
  placed facing up it climbs north to a wall walk (`walk_on` Ramp 64).

Put them into the example and the starter library through the editor (`write_asset`, `upsert_def` of the models
and the props, then `library_send` of the props with `replace`) and write the starter history."""
import math
import os
import sys

import bmesh
import bpy

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
U_PX, V_PX = 128.0, 63.0  # world pixels one repeat of the picture covers (1024 x 504 at 8 a pixel)
rng_state = [777]


def rnd():
    rng_state[0] = (rng_state[0] * 1103515245 + 12345) % (1 << 31)
    return rng_state[0] / float(1 << 31)


def B(gx, gy, h=0.0):
    return (gx, -gy, h)


def material(png):
    img = bpy.data.images.load(os.path.abspath(png))
    m = bpy.data.materials.new("town_wall_stone")
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = img
    tex.interpolation = "Linear"
    tex.extension = "REPEAT"
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.95
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.1
    return m


def clip_cells(pts, uvs, wrap_v=True):
    """Cuts a face (3D points with texture coordinates) at whole texture coordinates, each piece's coordinates moved
    into 0..1: the game samples a model's texture clamped to its edge (it doesn't repeat), so a face whose
    coordinates ran past 1 would smear the texture's last row instead of repeating it. Returns [(pts, uvs)]."""
    def clip(poly, axis, value, keep_above):
        out = []
        for i in range(len(poly)):
            p, q = poly[i], poly[(i + 1) % len(poly)]
            pin = (p[1][axis] >= value) if keep_above else (p[1][axis] <= value)
            qin = (q[1][axis] >= value) if keep_above else (q[1][axis] <= value)
            if pin:
                out.append(p)
            if pin != qin:
                t = (value - p[1][axis]) / (q[1][axis] - p[1][axis])
                out.append((tuple(p[0][k] + (q[0][k] - p[0][k]) * t for k in range(3)), tuple(p[1][k] + (q[1][k] - p[1][k]) * t for k in range(2))))
        return out
    poly = list(zip(pts, uvs))
    us, vs = [uv[0] for uv in uvs], [uv[1] for uv in uvs]
    eps = 1e-6
    cells_u = range(math.floor(min(us) + eps), max(math.ceil(max(us) - eps), math.floor(min(us) + eps) + 1))
    cells_v = range(math.floor(min(vs) + eps), max(math.ceil(max(vs) - eps), math.floor(min(vs) + eps) + 1)) if wrap_v else [0]
    pieces = []
    for ku in cells_u:
        for kv in cells_v:
            piece = clip(clip(poly, 0, ku, True), 0, ku + 1, False)
            if wrap_v and piece:
                piece = clip(clip(piece, 1, kv, True), 1, kv + 1, False)
            if len(piece) >= 3:
                pieces.append(([p for p, _ in piece], [(uv[0] - ku, uv[1] - (kv if wrap_v else 0)) for _, uv in piece]))
    return pieces


class Builder:
    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")

    def face(self, pts, uvs, out=None):
        """A face; its normal turned toward `out` (game coordinates: the game draws both sides of a face but lights
        it by its normal)."""
        for piece, coords in clip_cells(pts, [(a / U_PX, c / V_PX) for a, c in uvs]):
            verts = [self.bm.verts.new(B(*p)) for p in piece]
            f = self.bm.faces.new(verts)
            for loop, uv in zip(f.loops, coords):
                loop[self.uv].uv = uv
            if out is not None:
                f.normal_update()
                o = B(*out)
                if f.normal.x * o[0] + f.normal.y * o[1] + f.normal.z * o[2] < 0:
                    f.normal_flip()

    def quad(self, pts, out=None):
        """A planar face: its texture laid on it as a wall's courses are, level (upright faces: u along the
        ground, v up; level faces: u east, v south)."""
        n = [(pts[1][i] - pts[0][i]) for i in range(3)], [(pts[2][i] - pts[0][i]) for i in range(3)]
        nx = n[0][1] * n[1][2] - n[0][2] * n[1][1]
        ny = n[0][2] * n[1][0] - n[0][0] * n[1][2]
        nz = n[0][0] * n[1][1] - n[0][1] * n[1][0]
        if abs(nz) >= max(abs(nx), abs(ny)):
            uvs = [(p[0], p[1]) for p in pts]
        elif abs(nx) >= abs(ny):
            uvs = [(p[1], p[2]) for p in pts]
        else:
            uvs = [(p[0], p[2]) for p in pts]
        return self.face(pts, uvs, out)

    def box(self, lo, hi, top=True, bottom=False, sides="nsew"):
        (x0, y0, z0), (x1, y1, z1) = [min(a, b) for a, b in zip(lo, hi)], [max(a, b) for a, b in zip(lo, hi)]
        if "s" in sides:
            self.quad([(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)], (0, 1, 0))
        if "n" in sides:
            self.quad([(x1, y0, z0), (x0, y0, z0), (x0, y0, z1), (x1, y0, z1)], (0, -1, 0))
        if "e" in sides:
            self.quad([(x1, y1, z0), (x1, y0, z0), (x1, y0, z1), (x1, y1, z1)], (1, 0, 0))
        if "w" in sides:
            self.quad([(x0, y0, z0), (x0, y1, z0), (x0, y1, z1), (x0, y0, z1)], (-1, 0, 0))
        if top:
            self.quad([(x0, y1, z1), (x1, y1, z1), (x1, y0, z1), (x0, y0, z1)], (0, 0, 1))
        if bottom:
            self.quad([(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)], (0, 0, -1))

    def finish(self, name, mat):
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=0.0001)
        self.bm.normal_update()
        me = bpy.data.meshes.new(name)
        self.bm.to_mesh(me)
        self.bm.free()
        me.materials.append(mat)
        for p in me.polygons:
            p.use_smooth = False
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


WALK = 64.0
MERLON_TOP = 88.0
INNER_TOP = 72.0


def battlements(b, x0, x1, y0, y1, z, height=24.0, merlon=11.0, crenel=7.0, along="x"):
    """A parapet from z up 10 px, then merlons to z + height with gaps (crenels), along x (or y) between x0..x1 /
    y0..y1, with a coping lip."""
    if along == "x":
        b.box((x0, y0, z), (x1, y1, z + 10.0))
        n = max(1, int((x1 - x0 + crenel) // (merlon + crenel)))
        gap = ((x1 - x0) - n * merlon) / max(1, n - 1) if n > 1 else 0.0
        for k in range(n):
            a = x0 + k * (merlon + gap)
            b.box((a, y0 - 0.6, z + 10.0), (a + merlon, y1 + 0.6, z + height))
            b.box((a - 0.8, y0 - 1.4, z + height), (a + merlon + 0.8, y1 + 1.4, z + height + 2.0))
    else:
        b.box((x0, y0, z), (x1, y1, z + 10.0))
        n = max(1, int((y1 - y0 + crenel) // (merlon + crenel)))
        gap = ((y1 - y0) - n * merlon) / max(1, n - 1) if n > 1 else 0.0
        for k in range(n):
            a = y0 + k * (merlon + gap)
            b.box((x0 - 0.6, a, z + 10.0), (x1 + 0.6, a + merlon, z + height))
            b.box((x0 - 1.4, a - 0.8, z + height), (x1 + 1.4, a + merlon + 0.8, z + height + 2.0))


def piece_wall(b, back=False):
    """4 tiles of wall: a battered outer face, the wall walk at 64, battlements outside, a low parapet inside."""
    s = -1.0 if not back else 1.0  # the outer side (north: -1)
    L, T = 64.0, 48.0
    outer, inner = s * T, -s * T
    batter = 5.0
    top_outer = outer - s * batter  # where the outer face meets the walk's level
    # the outer face, sloping in a little (a batter) as it rises; the inner face upright
    b.quad([(-L, outer, 0.0), (L, outer, 0.0), (L, top_outer, WALK), (-L, top_outer, WALK)], (0, s, 0.2))
    b.quad([(-L, inner, 0.0), (L, inner, 0.0), (L, inner, WALK), (-L, inner, WALK)], (0, -s, 0))
    # the wall walk, paved
    lo_y, hi_y = sorted((top_outer, inner))
    b.quad([(-L, hi_y, WALK), (L, hi_y, WALK), (L, lo_y, WALK), (-L, lo_y, WALK)], (0, 0, 1))
    # the ends (a stretch meets a tower, the gatehouse or another stretch: seen only at a free end)
    for x in (-L, L):
        b.quad([(x, outer, 0.0), (x, inner, 0.0), (x, inner, WALK), (x, top_outer, WALK)], (x, 0, 0))
    # a plinth along the foot outside, and a string course under the battlements
    b.box((-L, min(outer, outer + s * 3.0), 0.0), (L, max(outer, outer + s * 3.0), 10.0), sides="ns")
    b.box((-L, min(top_outer, top_outer + s * 2.5), WALK - 6.0), (L, max(top_outer, top_outer + s * 2.5), WALK - 2.0), sides="ns")
    # battlements on the outer edge, a low parapet on the inner one
    po = sorted((top_outer, top_outer - s * 8.0))
    battlements(b, -L, L, po[0], po[1], WALK, height=MERLON_TOP - WALK)
    pi = sorted((inner, inner + s * 6.0))
    b.box((-L, pi[0], WALK), (L, pi[1], INNER_TOP))
    b.box((-L, pi[0] - 1.0, INNER_TOP), (L, pi[1] + 1.0, INNER_TOP + 1.6))


def arrow_slit(b, x, y, z, face="s", h=16.0):
    """A dark recess for an arrow slit: a thin box set into the face."""
    if face in "ns":
        d = 1.0 if face == "s" else -1.0
        b.box((x - 1.6, y - 0.5 * d, z), (x + 1.6, y + 0.3 * d, z + h))
    else:
        d = 1.0 if face == "e" else -1.0
        b.box((x - 0.5 * d, y - 1.6, z), (x + 0.3 * d, y + 1.6, z + h))


def tower_block(b, x0, x1, y0, y1, top, slits=True):
    b.box((x0, y0, 0.0), (x1, y1, top - 14.0))
    b.box((x0 - 2.0, y0 - 2.0, top - 18.0), (x1 + 2.0, y1 + 2.0, top - 14.0))  # string course
    # battlements round the top, standing out a little on corbels
    o = 3.0
    b.box((x0 - o, y0 - o, top - 14.0), (x1 + o, y1 + o, top - 10.0))
    battlements(b, x0 - o, x1 + o, y0 - o, y0 - o + 7.0, top - 10.0, height=24.0)
    battlements(b, x0 - o, x1 + o, y1 + o - 7.0, y1 + o, top - 10.0, height=24.0)
    battlements(b, x0 - o, x0 - o + 7.0, y0 - o + 7.0, y1 + o - 7.0, top - 10.0, height=24.0, along="y")
    battlements(b, x1 + o - 7.0, x1 + o, y0 - o + 7.0, y1 + o - 7.0, top - 10.0, height=24.0, along="y")
    if slits:
        for z in (34.0, 78.0):
            arrow_slit(b, (x0 + x1) / 2, y1, z, "s")
            arrow_slit(b, x1, (y0 + y1) / 2, z, "e")
            arrow_slit(b, (x0 + x1) / 2, y0, z, "n")
            arrow_slit(b, x0, (y0 + y1) / 2, z, "w")


def piece_tower(b):
    tower_block(b, -64.0, 64.0, -64.0, 64.0, 136.0)
    b.box((-66.0, -66.0, 0.0), (66.0, 66.0, 8.0))  # plinth


def piece_gatehouse(b):
    """Two towers 3 tiles wide and between them the way through, 2 tiles wide, under a round arch."""
    L, T = 128.0, 64.0
    top = 128.0
    for (x0, x1) in ((-L, -32.0), (32.0, L)):
        tower_block(b, x0, x1, -T, T, top + 16.0, slits=True)
    # over the way: the arch's wall on both faces, the vault under it, the walk on top
    spring, crown = 52.0, 72.0
    segs = 12
    for face_y, d in ((T, 1.0), (-T, -1.0)):
        # the face above the arch: a band of stones from the arch's curve up to the top
        for k in range(segs):
            a0, a1 = math.pi * k / segs, math.pi * (k + 1) / segs
            xa, za = -32.0 * math.cos(a0), spring + (crown - spring) * math.sin(a0)
            xb, zb = -32.0 * math.cos(a1), spring + (crown - spring) * math.sin(a1)
            pts = [(xa, face_y, za), (xb, face_y, zb), (xb, face_y, top), (xa, face_y, top)]
            b.quad(pts, (0, d, 0))
            # the vault's underside between the two faces
            und = [(xa, -T, za), (xb, -T, zb), (xb, T, zb), (xa, T, za)]
            b.quad(und, ((xa + xb) / 2 * 0.3, 0, -1))
        # voussoirs: a ring of stones round the arch standing out a little
        for k in range(segs):
            a0, a1 = math.pi * k / segs, math.pi * (k + 1) / segs
            for (r0, r1) in ((32.0, 38.0),):
                p = lambda r, a: (-r * math.cos(a), face_y + d * 1.2, spring + (crown - spring) * (r / 32.0) * math.sin(a))
                pts = [p(r0, a0), p(r0, a1), p(r1, a1), p(r1, a0)]
                b.quad(pts, (0, d, 0))
    # the way's side walls (the towers' inner faces) below the arch
    b.box((-32.0, -T, top), (32.0, T, top + 1.0), top=True, sides="")
    battlements(b, -32.0, 32.0, T - 7.0, T, top, height=24.0)
    battlements(b, -32.0, 32.0, -T, -T + 7.0, top, height=24.0)
    # a portcullis hanging in its slot, raised: its iron grid seen under the arch
    for x in range(-26, 27, 8):
        b.box((x - 1.0, -2.0, spring + 4.0), (x + 1.0, 2.0, crown + 18.0))
    for z in (spring + 6.0, spring + 14.0):
        b.box((-30.0, -1.6, z), (30.0, 1.6, z + 2.0))


def piece_stairs(b):
    """A stone stair 1 tile wide rising from the ground at its north end to 64 at its south end, on a solid
    wall of stone with a low parapet on its west side."""
    n = 16
    y0, y1 = -64.0, 64.0
    for k in range(n):
        ya = y0 + (y1 - y0) * k / n
        yb = y0 + (y1 - y0) * (k + 1) / n
        h = WALK * (k + 1) / n
        b.box((-16.0, ya, 0.0), (16.0, yb, h), top=True, sides="ew" + ("s" if k == n - 1 else ""))
        b.box((-16.0, ya, h - 0.01), (16.0, ya + 1.2, h + 0.01), top=False, sides="n")
    b.box((-16.0, y0 - 0.5, 0.0), (16.0, y0, 0.6), sides="n")
    # the parapet along its west side, stepping up with it
    for k in range(4):
        ya = y0 + 32.0 * k
        b.box((-17.0, ya, WALK * k / 4), (-12.0, ya + 32.0, WALK * (k + 1) / 4 + 10.0))


PIECES = {
    "town_wall_3d": lambda b: piece_wall(b, back=False),
    "town_wall_back_3d": lambda b: piece_wall(b, back=True),
    "town_wall_tower_3d": piece_tower,
    "town_gatehouse_3d": piece_gatehouse,
    "town_wall_stairs_3d": piece_stairs,
}


def main(png, out_dir):
    os.makedirs(out_dir, exist_ok=True)
    for name, fn in PIECES.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        rng_state[0] = 777 + sum(map(ord, name))
        b = Builder()
        fn(b)
        ob = b.finish(name, material(png))
        bpy.ops.object.select_all(action="DESELECT")
        ob.select_set(True)
        path = os.path.join(out_dir, name + ".glb")
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_apply=True,
                                  export_image_format="JPEG", export_jpeg_quality=86, export_tangents=False)
        zs = [v.co.z for v in ob.data.vertices]
        print(f"[kit] {name} height {max(zs) - min(zs):.2f} from {min(zs):.2f} to {max(zs):.2f} size x{ob.dimensions.x:.1f} y{ob.dimensions.y:.1f} tris {sum(len(p.vertices) - 2 for p in ob.data.polygons)}")


if __name__ == "__main__":
    if len(argv) != 2:
        print(__doc__)
        sys.exit(1)
    main(argv[0], argv[1])
