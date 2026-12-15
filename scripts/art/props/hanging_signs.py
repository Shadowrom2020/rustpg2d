"""python3 scripts/art/props/hanging_signs.py OUT_DIR [SIGN...]: the four shop signs of the village (the tavern's,
the bakery's, the smithy's and the apothecary's: models `sign_tavern_3d`, `sign_bakery_3d`, `sign_smithy_3d`,
`sign_apothecary_3d`) as real hanging signs (the same bytes each run; needs numpy and Pillow).

Each model is a small wall plate, an arm of wrought iron that comes out of the wall, a brace under the arm, two
iron collars with hangers, and a board with a thickness that hangs under the arm at a right angle to the wall
(its faces look along the street) and shows the shop's emblem on BOTH faces. The emblem and the planks are cut
from the board of the old painted picture (`pictures/sign_*.png`, painted in perspective: the board's face is
straightened by a quad transform) and put into a frame of oak painted here; everything else is simple shapes.
The whole model is one 256 x 256 texture (the board's face, the oak of its edges, the iron).

Units: world pixels (a tile is 32; the glb is written in tiles as `painted.py` writes it). The model's origin is
where the prop's hitbox has its middle. The signs hang on walls as the wall torch does (`wall_torch.py`): the prop's
`hitbox` is 32 x 12 and its `snap` 32, so the editor puts it on a wall's face (`build::hangs_on_wall`,
`Workspace::wall_mount`: a wall piece's, or a house's south or east wall where it is clicked along it), its feet on
the wall's line (turned to face east on an east wall); the origin is 6 px north of the feet, so the wall is WALL =
6 px south of the origin, the plate's back on the hitbox's front edge; the arm runs south from it (`facing: Down`: the engine turns the model by the
entity's facing, so a sign on an east face uses `Right`...), and the whole model hangs in the air: the board's
lower edge is BOARD_LOW px above the ground, at a figure's head (41 px: the hero's hair just touches it), the arm is just under the eaves (the
walls are 64 px high; the roof's overhang hides the arm's root from the view). The model definition's `height` is the model's own height in pixels (its top minus its
lowest point: the engine scales a model by `height` over the mesh's extent, and puts the lowest point
`lowest * height / extent` above the origin's ground, so the sign hangs at the height it is built at).

Put them into the example and the starter library through the editor's agent server (`write_asset` of the four
models, `upsert_def` of the model definitions with their `height` as this script prints it, `library_send` with
`replace`) and write the starter history.
"""
import json
import math
import os
import sys

import numpy as np
from PIL import Image, ImageEnhance, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import painted  # noqa: E402  (beside this script: the glb writer and the mesh)

PICTURES = os.path.join(HERE, "pictures")

# ---- the sizes (world pixels)
WALL = 6.0  # the wall's face, south of the origin: the hitbox (32 x 12) has its middle 6 px north of its feet, and the editor puts the feet on the wall's line
PLATE = (4.5, 10.0, 1.4)  # the plate on the wall: width (x), height, thickness
ARM_T = 2.2  # the arm's thickness (square)
ARM_LEN = 22.0  # from the wall
BOARD_W, BOARD_H, BOARD_T = 16.0, 15.5, 2.2  # along the arm (across the street's direction), up, thick
BOARD_LOW = 39.0  # the board's lower edge above the ground
BOARD_NEAR = 4.5  # the board's near edge from the wall
HANG = 1.6  # the hangers' length
ARM_Y = BOARD_LOW + BOARD_H + HANG + ARM_T / 2  # the arm's middle


def wood(rng, w, h, base, streak=14):
    """Oak planks running along the texture's height: a base colour with grain."""
    col = rng.normal(0, streak, (1, w, 1)) * 0.5 + rng.normal(0, 3, (h, w, 1))
    for _ in range(3):
        col = col + np.roll(col, 1, 1) * 0.0
    img = np.asarray(base, float)[None, None, :] + col
    # darker seams every 24 px along the width
    for x in range(0, w, 24):
        img[:, x:x + 1] *= 0.7
    return np.clip(img, 0, 255)


def iron(rng, w, h):
    base = np.array([58, 56, 60], float)
    img = base[None, None, :] + rng.normal(0, 5, (h, w, 1)) + (np.linspace(0, 1, w)[None, :, None] - 0.5) * 8
    return np.clip(img, 0, 255)


def face_of(name, rng, tex_w=int(BOARD_W * 8), tex_h=int(BOARD_H * 8), frame=9):
    """The board's face: the old picture's board face straightened, in a frame of oak."""
    im = Image.open(os.path.join(PICTURES, f"sign_{name}.png")).convert("RGBA")
    quad = QUADS[name]
    inset = 3
    (x0, y0), (x1, y1), (x2, y2), (x3, y3) = quad  # TL TR BR BL of the face on the picture
    iw, ih = tex_w - 2 * frame, tex_h - 2 * frame
    # a straight inset of the quad on every side
    tl, tr, br, bl = (np.array(p, float) for p in quad)
    u, v = (tr - tl) / np.linalg.norm(tr - tl), (bl - tl) / np.linalg.norm(bl - tl)
    q = [tl + u * inset + v * inset, tr - u * inset + v * inset, br - u * inset - v * inset, bl + u * inset - v * inset]
    data = [c for p in (q[0], q[3], q[2], q[1]) for c in p]  # PIL wants UL, LL, LR, UR
    face = im.transform((iw, ih), Image.QUAD, data, Image.BICUBIC).convert("RGB")
    # crisper and stronger: the emblem is small on the screen (the model is drawn at about 2 px a texel's 4)
    face = ImageEnhance.Contrast(face).enhance(1.35)
    face = ImageEnhance.Color(face).enhance(1.3)
    face = ImageEnhance.Brightness(face).enhance(1.3)  # (a sign is dim at night: the scene's light does the rest)
    face = face.filter(ImageFilter.UnsharpMask(radius=1.5, percent=90, threshold=2))
    out = np.zeros((tex_h, tex_w, 3), float)
    oak = wood(rng, tex_w, tex_h, (104, 70, 40), 8)
    # frame: the oak with a lit top / left and a shaded bottom / right bevel
    out[:] = oak
    bev = np.ones((tex_h, tex_w, 1))
    bev[:3] *= 1.25
    bev[:, :3] *= 1.15
    bev[-3:] *= 0.7
    bev[:, -3:] *= 0.75
    out *= bev
    # the face sunk in the frame with a dark line
    out[frame - 2:tex_h - frame + 2, frame - 2:tex_w - frame + 2] *= 0.45
    out[frame:tex_h - frame, frame:tex_w - frame] = np.asarray(face, float)
    return np.clip(out, 0, 255)


# the board's face on the old pictures: top left, top right, bottom right, bottom left (picture pixels)
QUADS = {
    "tavern": ((55, 76), (143, 93), (143, 187), (55, 168)),
    "bakery": ((60, 78), (150, 99), (150, 181), (60, 160)),
    "smithy": ((42, 80), (122, 100), (122, 186), (42, 164)),
    "apothecary": ((47, 78), (137, 98), (137, 182), (47, 160)),
}


class Atlas:
    """The model's texture: the board's face, the oak of the edges, the iron (regions of 256 x 256)."""

    FACE = (4, 4)  # top left of the face
    OAK = (140, 4, 100, 60)
    IRON = (140, 80, 100, 60)

    def __init__(self, name):
        rng = np.random.default_rng(sum(map(ord, name)))
        self.img = np.zeros((256, 256, 3), float)
        face = face_of(name, rng)
        self.face_size = face.shape[1], face.shape[0]
        self.img[4:4 + face.shape[0], 4:4 + face.shape[1]] = face
        x, y, w, h = self.OAK
        self.img[y:y + h, x:x + w] = wood(rng, w, h, (92, 62, 36), 10)
        x, y, w, h = self.IRON
        self.img[y:y + h, x:x + w] = iron(rng, w, h)
        # the rest: spread the iron so mip levels don't bleed pink
        mask = np.ones((256, 256), bool)
        self.img[(self.img.sum(2) == 0)] = np.array([58, 56, 60])

    def texture(self, cutout=False):
        return np.concatenate([self.img / 255.0, np.ones((256, 256, 1))], -1).astype(np.float32)

    def uv(self, region, rect=(0, 0, 1, 1)):
        """Texture coordinates of the corners BL BR TR TL of a region (x, y, w, h in texture pixels), or of
        the part `rect` (fractions) of it."""
        x, y, w, h = region
        u0, v0, u1, v1 = rect
        a, b = (x + u0 * w + 0.5) / 256.0, (x + u1 * w - 0.5) / 256.0
        c, d = (y + v0 * h + 0.5) / 256.0, (y + v1 * h - 0.5) / 256.0
        return [[a, d], [b, d], [b, c], [a, c]]


def quad(mesh, p, n, uv):
    mesh.tri_list(np.array(p, float), [n] * 4, uv, [(0, 1, 2), (0, 2, 3)])


def box(mesh, lo, hi, uv_of, skip=()):
    """An axis-aligned box lo..hi; `uv_of(face)` gives the corners' texture coordinates."""
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    faces = {
        "+x": ([(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)], (1, 0, 0)),
        "-x": ([(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)], (-1, 0, 0)),
        "+y": ([(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)], (0, 1, 0)),
        "-y": ([(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], (0, -1, 0)),
        "+z": ([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], (0, 0, 1)),
        "-z": ([(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)], (0, 0, -1)),
    }
    for f, (p, n) in faces.items():
        if f not in skip:
            quad(mesh, p, n, uv_of(f))


def prism_x(mesh, poly, x0, x1, uv_of):
    """A polygon given in (z, y) extruded between x0 and x1 (a brace): convex, counter-clockwise seen from +x."""
    n = len(poly)
    front = [(x1, y, z) for z, y in poly]
    back = [(x0, y, z) for z, y in poly]
    uv = uv_of(None)
    for i in range(1, n - 1):
        mesh.tri_list([front[0], front[i], front[i + 1]], [(1, 0, 0)] * 3, [uv[0], uv[1], uv[2]], [(0, 1, 2)])
        mesh.tri_list([back[0], back[i], back[i + 1]], [(-1, 0, 0)] * 3, [uv[0], uv[1], uv[2]], [(0, 1, 2)])
    for i in range(n):
        j = (i + 1) % n
        (za, ya), (zb, yb) = poly[i], poly[j]
        d = np.array([zb - za, yb - ya])
        nz, ny = d[1], -d[0]
        ln = math.hypot(nz, ny) or 1.0
        nn = (0, ny / ln, nz / ln)
        cz, cy = np.mean([p[0] for p in poly]), np.mean([p[1] for p in poly])
        if (cz - za) * nz + (cy - ya) * ny > 0:  # the normal must point away from the middle
            nn = (0, -nn[1], -nn[2])
        quad(mesh, [(x0, ya, za), (x1, ya, za), (x1, yb, zb), (x0, yb, zb)], nn, uv_of(None))


def build(name):
    atlas = Atlas(name)
    mesh = painted.Mesh()
    ir = lambda f: atlas.uv(Atlas.IRON, (0.2, 0.2, 0.8, 0.8))
    oak = lambda f: atlas.uv(Atlas.OAK, (0.1, 0.1, 0.9, 0.9))
    z0 = WALL - 0.3  # a little into the wall: no gap
    pw, ph, pt = PLATE
    # the wall plate (a little taller than the arm, a pad on the wall)
    box(mesh, (-pw / 2, ARM_Y - ph / 2, z0), (pw / 2, ARM_Y + ph / 2, WALL + pt), ir, skip=("-z",))
    # the arm
    a = ARM_T / 2
    box(mesh, (-a, ARM_Y - a, WALL + pt - 0.2), (a, ARM_Y + a, WALL + ARM_LEN), ir, skip=("-z",))
    # the arm's tip: a bar end a little thicker
    box(mesh, (-a - 0.3, ARM_Y - a - 0.3, WALL + ARM_LEN - 1.6), (a + 0.3, ARM_Y + a + 0.3, WALL + ARM_LEN + 0.2), ir)
    # the brace: a thin strut from low on the plate up to the arm
    bz, by = WALL + 8.0, ARM_Y - a
    poly = [(WALL + pt - 0.2, ARM_Y - ph / 2 + 0.2), (bz, by), (bz - 3.0, by), (WALL + pt - 0.2, ARM_Y - ph / 2 + 2.6)]
    prism_x(mesh, poly[::-1], -0.6, 0.6, ir)
    # the board (its faces look along the street)
    top = BOARD_LOW + BOARD_H
    zs, zn = WALL + BOARD_NEAR, WALL + BOARD_NEAR + BOARD_W
    h = BOARD_T / 2
    fw, fh = atlas.face_size
    fu = atlas.uv((4, 4, fw, fh), (0, 0, 1, 1))  # BL BR TR TL of the face
    # +x face seen from the east: left is south (+z)
    quad(mesh, [(h, BOARD_LOW, zn), (h, BOARD_LOW, zs), (h, top, zs), (h, top, zn)], (1, 0, 0), fu)  # (north is on the right of this face seen from the street)
    # -x face seen from the west: left is north
    quad(mesh, [(-h, BOARD_LOW, zs), (-h, BOARD_LOW, zn), (-h, top, zn), (-h, top, zs)], (-1, 0, 0), fu)
    # edges
    quad(mesh, [(-h, top, zn), (h, top, zn), (h, top, zs), (-h, top, zs)], (0, 1, 0), oak(None))
    quad(mesh, [(-h, BOARD_LOW, zs), (h, BOARD_LOW, zs), (h, BOARD_LOW, zn), (-h, BOARD_LOW, zn)], (0, -1, 0), oak(None))
    quad(mesh, [(-h, BOARD_LOW, zn), (h, BOARD_LOW, zn), (h, top, zn), (-h, top, zn)], (0, 0, 1), oak(None))
    quad(mesh, [(h, BOARD_LOW, zs), (-h, BOARD_LOW, zs), (-h, top, zs), (h, top, zs)], (0, 0, -1), oak(None))
    # the collars on the arm and the hangers down to the board
    for zc in (zs + 2.0, zn - 2.0):
        box(mesh, (-a - 0.5, ARM_Y - a - 0.5, zc - 1.0), (a + 0.5, ARM_Y + a + 0.5, zc + 1.0), ir)
        box(mesh, (-0.5, top, zc - 0.5), (0.5, ARM_Y - a - 0.4, zc + 0.5), ir)
        box(mesh, (-0.9, top - 0.3, zc - 0.9), (0.9, top + 0.9, zc + 0.9), ir)
    return atlas, mesh


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    only = sys.argv[2:]
    os.makedirs(out, exist_ok=True)
    report = {}
    for name in QUADS:
        if only and name not in only:
            continue
        atlas, mesh = build(name)
        path = os.path.join(out, f"sign_{name}_3d.glb")
        painted.write_glb(path, mesh, atlas)
        lo, hi = mesh.bounds()
        report[name] = dict(file=path, triangles=mesh.triangles(), height=round(float(hi[1] - lo[1]), 1), lowest=round(float(lo[1]), 1), width=round(float(hi[0] - lo[0]), 1), depth=round(float(hi[2] - lo[2]), 1))
        print(name, json.dumps(report[name]))


if __name__ == "__main__":
    main()
