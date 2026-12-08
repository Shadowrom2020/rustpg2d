"""The pier and bridge kit: 3D models of plank decks, a ramp, piles, a bollard, a railing and two arched bridge
spans, built in Blender from boxes and posts on one wood texture made from the *Plank deck* material's picture.

  blender -b --factory-startup -P scripts/art/props/pier_kit.py -- PLANK_DECK.png OUT_DIR

(PLANK_DECK.png: `example_project/materials/painted/plank_deck.png`). Writes `pier_kit_atlas.png` and the
models `pier_deck_3d.glb`, `pier_deck_end_3d.glb`, `pier_ramp_3d.glb`, `pier_pile_3d.glb`, `pier_bollard_3d.glb`,
`pier_railing_3d.glb` and `bridge_span_3d.glb`, and prints each model's height (the
`height` of its model definition: one model unit is one world pixel). The same bytes each run.

Units: world pixels (a tile 32). The pieces are built running east (their length along x, their front at +x: the
end a ramp rises to) and turned at the end to face south, as a prop facing down shows its model: x east, y up,
z south in the file. A piece's origin is the middle of its footprint on the ground; piles reach 14 px below it
(into the water, hidden there by the ground). The props walked on (`PropDef.walk_on`) say the tops these models
have: decks and the ramp 12 px (the ramp rising from 0 at its back), the bridge an arch 10 px high in its middle
(`bridge_span`: 96 px long and wide, over a brook of two or three tiles).

Put them into the example and the starter library through the editor (`write_asset`, `upsert_def` of the models
and the props, then `library_send` of the props with `replace`) and write the starter history."""
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

TEXELS = 2.0 / 512.0  # uv per world pixel (the atlas: 512 wide, two texels a world pixel)
PLANK, BEAM, DARK = 0.0, 0.5, 0.75  # v where each region starts (planks: the top half; beams; dark wet wood)
TOP = 12.0  # the decks' top
PLANK_W, GAP, PLANK_T = 6.0, 0.45, 1.5

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
rng_state = [12345]


def rnd():
    rng_state[0] = (rng_state[0] * 1103515245 + 12345) % (1 << 31)
    return rng_state[0] / float(1 << 31)


def make_atlas(plank_png, out_png):
    """The kit's one texture, 512 x 1024: the plank deck's picture halved (planks), then a darker brown beam wood
    and a dark, greenish wet wood for the piles (each the planks' upper half recoloured)."""
    src = bpy.data.images.load(os.path.abspath(plank_png))
    w, h = src.size
    px = np.array(src.pixels[:], dtype=np.float32).reshape(h, w, 4)
    bpy.data.images.remove(src)
    half = px[: h // 2 * 2, : w // 2 * 2].reshape(h // 2, 2, w // 2, 2, 4).mean(axis=(1, 3))  # 512 x 512
    if half.shape[1] != 512:
        idx = (np.arange(512) * half.shape[1] / 512).astype(int)
        half = half[idx][:, idx]
    rgb = half[..., :3]
    grey = rgb.mean(axis=2, keepdims=True)
    beam = (rgb * 0.62 + grey * 0.12) * np.array([1.0, 0.92, 0.85])
    wet = (rgb * 0.30 + grey * 0.12) * np.array([0.92, 1.0, 0.86])
    # (rows of Blender's pixels run bottom first: the planks at the top of the picture are v 0..0.5)
    atlas = np.zeros((1024, 512, 4), dtype=np.float32)
    atlas[..., 3] = 1.0
    atlas[512:, :, :3] = rgb
    atlas[256:512, :, :3] = beam[256:]
    atlas[0:256, :, :3] = wet[:256]
    img = bpy.data.images.new("pier_kit_atlas", 512, 1024, alpha=False)
    img.pixels[:] = np.clip(atlas, 0, 1).ravel().tolist()
    img.filepath_raw = os.path.abspath(out_png)
    img.file_format = "PNG"
    img.save()
    return img


def material(atlas):
    m = bpy.data.materials.new("pier_wood")
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = atlas
    tex.interpolation = "Linear"
    tex.extension = "EXTEND"
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.85
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.15
    return m


class Builder:
    """Boxes and posts gathered into one mesh with uvs into the atlas."""

    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")

    def _uv_face(self, f, grain, region, off, ref):
        n = f.normal
        span = 0.5 if region == PLANK else 0.25
        for loop in f.loops:
            p = loop.vert.co - ref
            ax = abs(n.x), abs(n.y), abs(n.z)
            # u runs along the grain where the face holds it; v across.
            if ax[2] >= max(ax[0], ax[1]):      # top or bottom
                along, across = (p.x, p.y) if grain == "x" else (p.y, p.x) if grain == "y" else (p.x, p.y)
            elif ax[0] >= ax[1]:                 # faces east / west
                along, across = (p.y, p.z) if grain == "y" else (p.z, p.y) if grain == "z" else (p.y, p.z)
            else:                                # faces north / south
                along, across = (p.x, p.z) if grain == "x" else (p.z, p.x) if grain == "z" else (p.x, p.z)
            u = off[0] + abs(along) * TEXELS
            v = region + min(off[1] + abs(across) * TEXELS, 0.999) * span
            loop[self.uv].uv = (u, 1.0 - v)

    def box(self, lo, hi, grain="x", region=PLANK, tilt=None):
        """An axis-aligned box from lo to hi (Blender coordinates); `tilt` (x, z, angle) turns it about Y."""
        # (Corners in either order: game y runs south, Blender's north. A box of negative size
        # would be inside out, its normals facing in.)
        lo, hi = [min(a, b) for a, b in zip(lo, hi)], [max(a, b) for a, b in zip(lo, hi)]
        res = bmesh.ops.create_cube(self.bm, size=1.0)
        verts = res["verts"]
        c = [(lo[i] + hi[i]) / 2 for i in range(3)]
        s = [hi[i] - lo[i] for i in range(3)]
        for v in verts:
            v.co = Vector((c[0] + v.co.x * s[0], c[1] + v.co.y * s[1], c[2] + v.co.z * s[2]))
        if tilt:
            px, pz, ang = tilt
            ca, sa = math.cos(ang), math.sin(ang)
            for v in verts:
                x, z = v.co.x - px, v.co.z - pz
                v.co.x, v.co.z = px + x * ca - z * sa, pz + x * sa + z * ca
        faces = {f for v in verts for f in v.link_faces}
        self.bm.normal_update()
        off = (rnd() * 0.6, rnd() * 0.5)
        ref = Vector(lo)
        for f in faces:
            self._uv_face(f, grain, region, off, ref)

    def post(self, x, y, z0, z1, r, sides=8, region=BEAM, cap=False):
        """An upright post of `sides` sides (round piles 8, square bollards 4) at Blender (x, y)."""
        lo, hi = [], []
        for k in range(sides):
            a = 2 * math.pi * (k + 0.5) / sides
            lo.append(self.bm.verts.new((x + r * math.cos(a), y + r * math.sin(a), z0)))
            hi.append(self.bm.verts.new((x + r * math.cos(a), y + r * math.sin(a), z1)))
        faces = [self.bm.faces.new((lo[k], lo[(k + 1) % sides], hi[(k + 1) % sides], hi[k])) for k in range(sides)]
        faces.append(self.bm.faces.new(list(reversed(lo))))
        faces.append(self.bm.faces.new(hi))
        self.bm.normal_update()
        off = (rnd() * 0.6, rnd() * 0.5)
        circ = 2 * math.pi * r
        for f in faces:
            for loop in f.loops:
                p = loop.vert.co
                ang = math.atan2(p.y - y, p.x - x) % (2 * math.pi)
                u = off[0] + (p.z - z0) * TEXELS
                v = region + ((off[1] + (ang / (2 * math.pi)) * circ * TEXELS) % 1.0) * 0.25
                loop[self.uv].uv = (u, 1.0 - v)
        if cap:
            self.post(x, y, z1, z1 + 1.5, r * 1.2, sides, region)

    def finish(self, name, mat):
        # Built running east; a prop facing down shows its model's south side: turn east to south.
        bmesh.ops.rotate(self.bm, verts=self.bm.verts, cent=(0, 0, 0), matrix=Matrix.Rotation(-math.pi / 2, 3, "Z"))
        me = bpy.data.meshes.new(name)
        self.bm.to_mesh(me)
        self.bm.free()
        me.materials.append(mat)
        for p in me.polygons:
            p.use_smooth = False
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def B(gx, gy, h=0.0):
    """Game coordinates (x east, y south, h up) in Blender's (y north)."""
    return (gx, -gy, h)


def deck_run(b, x0, x1, y0, y1, prof, beam_h=3.5, stringers=(3.0, None, -3.0)):
    """Planks from x0 to x1, each across the deck from y0 to y1, their tops on `prof(x)`; stringers along x under
    them (offsets from y0 when positive, from y1 when negative; None the middle)."""
    n = max(1, int(round((x1 - x0) / (PLANK_W + GAP))))
    w = (x1 - x0) / n
    for k in range(n):
        a, c = x0 + k * w + GAP / 2, x0 + (k + 1) * w - GAP / 2
        m = (a + c) / 2
        h = prof(m)
        slope = math.atan2(prof(c) - prof(a), c - a)
        jag = (rnd() - 0.5) * 1.6  # planks of slightly different lengths
        b.box(B(a, y0 - 0.5 + jag * 0.5, h - PLANK_T), B(c, y1 + 0.5 + jag, h), grain="y", region=PLANK, tilt=(m, h, slope))
    for s in stringers:
        y = (y0 + y1) / 2 if s is None else (y0 + s if s > 0 else y1 + s)
        beam_along(b, x0, x1, y, 3.0, beam_h, prof, under=PLANK_T)


def beam_along(b, x0, x1, gy, width, height, prof, under=0.0, pieces=None):
    """A beam along x at gy following `prof` (its top `under` below the profile)."""
    n = pieces or max(1, int(math.ceil((x1 - x0) / 16.0)))
    w = (x1 - x0) / n
    for k in range(n):
        a, c = x0 + k * w, x0 + (k + 1) * w
        m = (a + c) / 2
        top = prof(m) - under
        slope = math.atan2(prof(c) - prof(a), c - a)
        b.box(B(a - 0.2, gy - width / 2, top - height), B(c + 0.2, gy + width / 2, top), grain="x", region=BEAM, tilt=(m, top, slope))


def brace(b, xa, xb, gy, za, zb, t=1.6):
    """A diagonal brace in the upright plane at gy from (xa, za) to (xb, zb)."""
    length = math.hypot(xb - xa, zb - za)
    mx, mz = (xa + xb) / 2, (za + zb) / 2
    ang = math.atan2(zb - za, xb - xa)
    b.box(B(mx - length / 2, gy - t / 2, mz - t / 2), B(mx + length / 2, gy + t / 2, mz + t / 2), grain="x", region=BEAM, tilt=(mx, mz, ang))


def bent(b, x, y0, y1, top, piles=(3.0, None, -3.0)):
    """A row of piles across the deck at x under a headstock (the beam the stringers rest on)."""
    under = top - PLANK_T - 3.5
    b.box(B(x - 2.0, y0 - 1.5, under - 4.0), B(x + 2.0, y1 + 1.5, under), grain="y", region=BEAM)
    for s in piles:
        y = (y0 + y1) / 2 if s is None else (y0 + s if s > 0 else y1 + s)
        b.post(*B(x, y)[:2], -14.0, under - 0.5, 2.6, 8, DARK)


def railing(b, x0, x1, gy, prof, every=24.0, height=15.0, end_posts=True):
    """Posts every `every` px along x at gy with a top rail and a middle rail, following `prof`."""
    n = max(1, int(round((x1 - x0) / every)))
    for k in range(n + 1):
        if not end_posts and k in (0, n):
            continue
        x = x0 + (x1 - x0) * k / n
        b.box(B(x - 2.0, gy - 2.0, prof(x) - 1.0), B(x + 2.0, gy + 2.0, prof(x) + height), grain="z", region=BEAM)
    # (Rails thick enough to cast a shadow the sun's map keeps: thinner ones blurred away.)
    beam_along(b, x0, x1, gy, 3.6, 3.2, lambda x: prof(x) + height + 1.2)
    beam_along(b, x0, x1, gy, 2.8, 2.6, lambda x: prof(x) + height * 0.5)


# ---- the pieces (running east; the footprint's middle at the origin) ----

def flat(x):
    return TOP


def piece_deck(b):
    """A tile's length of pier, two tiles wide: planks on three stringers, the piles under its back end (a row of
    sections stands on a row of piles a tile; the end piece brings the last one)."""
    deck_run(b, -16, 16, -32, 32, flat)
    bent(b, -14.0, -32, 32, TOP)
    for y in (-32.8, 32.8):  # fascia: the deck's thickness seen from the side
        beam_along(b, -16, 16, y, 1.6, 4.5, flat, under=0.2, pieces=1)
    brace(b, -12.0, 15.0, -29.0, -2.0, TOP - PLANK_T - 7.5)
    brace(b, -12.0, 15.0, 29.0, TOP - PLANK_T - 7.5, -2.0)


def piece_deck_end(b):
    """The pier's last tile: a section with piles at both ends and an end board."""
    piece_deck(b)
    bent(b, 13.0, -32, 32, TOP)
    b.box(B(14.6, -33.6, TOP - 5.0), B(16.4, 33.6, TOP + 0.2), grain="y", region=BEAM)


def deck_first_plank_end(prof, x0=-16.0, x1=16.0):
    """Where the top of a deck run's first plank ends at x0 (x, height): it is turned along `prof` about its
    middle, as `deck_run` lays it."""
    n = max(1, int(round((x1 - x0) / (PLANK_W + GAP))))
    w = (x1 - x0) / n
    a, c = x0 + GAP / 2, x0 + w - GAP / 2
    m = (a + c) / 2
    ang = math.atan2(prof(c) - prof(a), c - a)
    return m - (m - a) * math.cos(ang), prof(m) - (m - a) * math.sin(ang)


def piece_ramp(b):
    """The way up from the quay: planks rising from the ground at its back (-x) to the deck's top at its front,
    on a sill."""
    prof = lambda x: max(0.15, TOP * (x + 16) / 32.0)
    deck_run(b, -16, 16, -32, 32, prof, beam_h=3.0)
    # The lip at the foot: a bevelled board whose top rises out of the ground (at its outer edge, x -23) to just
    # under the first plank's end, and runs on under that plank, so that no face of it stands up in front of the
    # plank (its top stood 0.4 px over the plank's end: a thin dark edge in the shade along the foot).
    ex, ez = deck_first_plank_end(prof)
    ez -= 0.03
    b.box(B(-23.0, -33.0, -3.0), B(ex + 1.5, 33.0, ez), grain="y", region=BEAM, tilt=(ex, ez, math.atan2(ez + 0.06, ex + 23.0)))
    for y in (-32.8, 32.8):
        beam_along(b, -16, 16, y, 1.6, 3.0, prof, under=0.2, pieces=4)


def piece_pile(b):
    b.post(0, 0, -14.0, 16.0, 2.6, 8, DARK, cap=False)


def piece_bollard(b):
    """A mooring post standing in the water beside a deck, its head above the planks."""
    b.post(0, 0, -14.0, TOP + 16.0, 3.4, 4, BEAM, cap=True)
    b.box(B(-4.2, -4.2, TOP + 4.0), B(4.2, 4.2, TOP + 6.0), grain="x", region=DARK)  # a rope-worn band


def piece_railing(b):
    """A tile's length of railing (lifted onto the deck it stands on)."""
    railing(b, -15, 15, 0, lambda x: 0.0, every=30.0)


def span(b, length, arch, width=96.0):
    half = length / 2
    prof = lambda x: max(0.6, arch * (1 - (x / half) ** 2))
    deck_run(b, -half, half, -width / 2 + 2, width / 2 - 2, prof, stringers=(4.0, None, -4.0))
    for y in (-width / 2 + 1.0, width / 2 - 1.0):
        beam_along(b, -half - 2, half + 2, y, 4.0, 6.5, lambda x: prof(x) + 1.2, pieces=int(length / 8))
        railing(b, -half + 6, half - 6, y, lambda x: prof(x) + 1.2, every=21.0)
    for x in (-half + 3.0, half - 3.0):  # sills on both banks
        b.box(B(x - 3.5, -width / 2 - 2, -1.5), B(x + 3.5, width / 2 + 2, 1.8), grain="y", region=BEAM)


def piece_span(b):
    """An arched bridge three tiles wide over a brook of two or three: 96 px long, 10 px high in the middle."""
    span(b, 96.0, 10.0)


def piece_span_long(b):
    """The same bridge five tiles long over a stream of three or four: 160 px long, 14 px high in the middle."""
    span(b, 160.0, 14.0)


PIECES = {
    "pier_deck_3d": piece_deck,
    "pier_deck_end_3d": piece_deck_end,
    "pier_ramp_3d": piece_ramp,
    "pier_pile_3d": piece_pile,
    "pier_bollard_3d": piece_bollard,
    "pier_railing_3d": piece_railing,
    "bridge_span_3d": piece_span,
    "bridge_span_long_3d": piece_span_long,
}


def main(plank_png, out_dir):
    os.makedirs(out_dir, exist_ok=True)
    atlas_png = os.path.join(out_dir, "pier_kit_atlas.png")
    for name, fn in PIECES.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        rng_state[0] = 12345 + sum(map(ord, name))
        atlas = make_atlas(plank_png, atlas_png)
        b = Builder()
        fn(b)
        ob = b.finish(name, material(atlas))
        bpy.ops.object.select_all(action="DESELECT")
        ob.select_set(True)
        path = os.path.join(out_dir, name + ".glb")
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_apply=True,
                                  export_image_format="JPEG", export_jpeg_quality=86, export_tangents=False)
        zs = [v.co.z for v in ob.data.vertices]
        print(f"[kit] {name} height {max(zs) - min(zs):.2f} from {min(zs):.2f} to {max(zs):.2f} size x{ob.dimensions.x:.1f} y{ob.dimensions.y:.1f}")


if __name__ == "__main__":
    if len(argv) != 2:
        print(__doc__)
        sys.exit(1)
    main(argv[0], argv[1])
