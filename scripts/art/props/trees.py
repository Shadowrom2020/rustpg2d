"""python3 scripts/art/props/trees.py LIBRARY OUT_DIR [PROP...]: 3D models of the pines, the spruces, the oaks, the reeds, the birches, the dead
trees, the apple trees and the herb bush, made from their painted pictures (the same bytes each run; needs numpy and Pillow).

LIBRARY is a library with every painting (`sprites/painted/`): the starter library until 0.42, which no longer
carries them (a prop drawn as a model names no picture); they are in git (`git archive 8fc4852e assets/starter_library/sprites/painted`).
A tree is put together from its picture (the first frame; the second, where there is one, is the stump):

- a star of eight upright half-cards round the trunk, each the picture's left or right half with its
  inner edge on the tree's axis, so from every side the tree shows its painted outline (the halves
  on the screen's right show the picture's right half). A picture that leans (the crooked pines)
  leans its axis the same way;
- tiers of branches: cards radiating from the axis, drooping, each a band of the picture's half at
  its height (needles, with the outline's ragged tips), turned a little from tier to tier, so seen from
  above the crown has depth instead of a flat cross;
- a trunk of eight sides in the painted bark, up into the crown.

The crown's normals point mostly to the sky (the painting has its own light and shade; the scene's
sun adds a little on its side). The colours are raised by GAIN: a model is lit where a picture is
drawn as painted, and lit like this it shows as bright as the picture by day.

A spruce (`spruce`) is simpler: the picture itself on a crossed star of four cards (each card in two pieces, above and below the
crown's base, showing the picture's half on each side) and a trunk of eight sides up into the crown: 64 triangles. Its colours are
brightened and warmed (SPRUCE's gain) to the painting's own.

The stump (the prop's *stump* state) is a turned shape read off the stump's outline and painted by
projecting the picture onto it (`painted.py` beside this script), the roots a crossed cut-out card.
The reeds are a star of whole cut-out cards.
The `LATER` table (birches, dead trees, apple trees, herb bush: 0.42) reads its sheets from `textures/painted/` of a folder instead
(they left the example and the starter library with their models: `git archive c4699d39 example_project/textures/painted`), and
builds each the oak's way with knobs for its kind (`oak()`'s docstring): a birch with pale bark has no boughs poking out of its
crown and a gap in the clumps on the camera's side so its painted white branches show, a dead tree is the painting's star and
trunk with the thin twigs' alpha raised, an apple tree keeps its fruit by the same gap, and its second frame (picked bare) and the
herb bush's are models of their own; the herb bush is `reeds()` with the cards that point at the camera left out.
An oak (`oak`) has the same star of half-cards, a trunk with boughs, and its crown's mass as clumps of leaves: each a few
crossed cards and one lying over them, of patches cut from the painted crown (brought to the crown's own brightness).

Units: world pixels while building (the files hold tiles: 32 world pixels); heights are made taller by
1 / cos 30 degrees, as the view shortens them. The model stands on the ground at the origin, the middle
of the prop's footprint. Writes OUT_DIR/<model>.glb and OUT_DIR/report.json (each prop's models with
their heights and triangles, for the model definitions).
"""
import json
import math
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import painted  # noqa: E402  (beside this script)

painted.GENERATOR = "R(ust)PG scripts/art/props/trees.py"
COS30 = painted.COS30
TALL = 1.0 / COS30
R2 = math.sqrt(2.0)
SCREEN_RIGHT = np.array([1.0, 0.0, -1.0]) / R2  # the ground direction the view shows as right
VIEW = np.array([1.0, 0.0, 1.0]) / R2  # toward the camera, on the ground
MARGIN = 4  # texels of a half-card's axis column laid before it (see `pine`)
SCALE = 8  # picture pixels per world pixel (the sheets' scale)
GAIN = np.array([1.07, 1.04, 0.95])  # (the sky's light is a little blue: the paint a little warmer)


def bleed(rgba, steps=16):
    """Spreads the colours outward from the opaque pixels (filtered samples at an edge find paint)."""
    rgb = rgba[..., :3].copy()
    have = rgba[..., 3] > 0.02
    for _ in range(steps):
        if have.all():
            break
        acc = np.zeros_like(rgb)
        cnt = np.zeros(have.shape)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            acc += np.roll(np.roll(rgb * have[..., None], dy, 0), dx, 1)
            cnt += np.roll(np.roll(have, dy, 0), dx, 1)
        grow = (~have) & (cnt > 0)
        rgb[grow] = acc[grow] / cnt[grow][:, None]
        have = have | grow
    return np.concatenate([rgb, rgba[..., 3:4]], -1)


class Atlas:
    """The model's texture (RGBA, 0..1, alpha cut at one half), as `painted.write_glb` asks for it."""

    def __init__(self, rgba):
        self.rgba = rgba

    def texture(self, cutout=False):
        return self.rgba


def bark_strip(t, y0, y1, tw):
    """The trunk's bark rows y0..y1 (picture rows), tw columns across its axis, opaque: where the
    cut falls outside the painted trunk (or on a bough, or leaves) a row takes the mean of its own bark."""
    rows = []
    for y in range(y0, max(y0 + 4, y1)):
        x0 = int(t.axis_x(y)) - tw // 2
        row = t.rgba[y, x0:x0 + tw].copy()
        good = row[:, 3] > 0.5
        # (Bark is brown and dull: a pixel greener than it is red is leaf.)
        good &= row[:, 1] < row[:, 0] * 1.25 + 0.03
        mean = row[good, :3].mean(0) if good.any() else (rows[-1][:, :3].mean(0) if rows else np.array([0.3, 0.22, 0.15], np.float32))
        row[~good, :3] = mean
        row[:, 3] = 1.0
        rows.append(row)
    return np.stack(rows)


def padded(atlas, mesh, share=0.5):
    """The atlas with empty rows under it (`share` of its height) and the mesh's v coordinates fitted to it. A card
    that stands edge-on to the view is a sliver a pixel wide, which the texture is read at its coarsest level for:
    the texture's average. A dense crown's average is more opaque than not, so the sliver drew as a thin dark line
    down the tree; with this much empty texture it is clear and the sliver drops out."""
    h = atlas.shape[0]
    extra = int(round(h * share))
    out = np.concatenate([atlas, np.zeros((extra,) + atlas.shape[1:], atlas.dtype)], 0)
    out[h:, :, :3] = atlas[-1:, :, :3]
    k = h / (h + extra)
    mesh.uvs = [np.asarray(u, float) * np.array([1.0, k]) for u in mesh.uvs]
    return out


def frame_of(library, sheet_file, frame_w, frame, frame_h=None):
    """A sheet's frame: the frames lie in rows of whole frame widths (a sheet one frame wide has them stacked)."""
    im = np.asarray(Image.open(os.path.join(library, sheet_file)).convert("RGBA")).astype(np.float32) / 255.0
    cols = max(1, im.shape[1] // frame_w)
    x0, y0 = (frame % cols) * frame_w, (frame // cols) * (frame_h or im.shape[0])
    return im[y0:y0 + (frame_h or im.shape[0]), x0:x0 + frame_w].copy()


def pow2(n, lo, hi):
    p = lo
    while p < n and p < hi:
        p *= 2
    return p


# ------------------------------------------------------------------ the pine


class Tree:
    """A painted tree's measures (picture pixels unless said)."""

    def __init__(self, rgba):
        self.rgba = rgba
        self.mask = rgba[..., 3] > 0.5
        ys = np.where(self.mask.any(1))[0]
        self.top, self.bottom = int(ys.min()), int(ys.max())
        self.width = np.array([np.count_nonzero(r) for r in self.mask])
        spans = [np.where(r)[0] for r in self.mask]
        self.left = np.array([s.min() if len(s) else -1 for s in spans])
        self.right = np.array([s.max() + 1 if len(s) else -1 for s in spans])
        # The trunk: its width in the rows just above the ground (below the roots' flare: the
        # narrowest of the lowest tenth), its middle where it stands.
        h = self.bottom - self.top
        low = range(self.bottom - max(4, h // 10), self.bottom - 2)
        self.trunk_w = float(np.median([self.width[y] for y in low]))
        foot = [y for y in range(self.bottom - 6, self.bottom + 1)]
        self.cx0 = float(np.mean([(self.left[y] + self.right[y]) / 2 for y in foot]))
        # The crown's bottom: going up from the ground, the first row (of three in a row) more
        # than twice as wide as the trunk.
        cb = self.top
        for y in range(self.bottom - 2, self.top, -1):
            if all(self.width[y - k] > 2.2 * self.trunk_w for k in range(3)):
                cb = y
                break
        self.cb = cb
        # The trunk's own width: between the crown and the roots' flare.
        mid = range(cb + (self.bottom - cb) * 3 // 10, self.bottom - (self.bottom - cb) * 3 // 10)
        if len(mid) >= 2:
            self.trunk_w = float(np.median([self.width[y] for y in mid]))
        # The axis: a line fitted through the rows' middles over the crown (weighted by width,
        # the upper rows more: the tip says where the top leans).
        rows = np.arange(self.top, cb + 1)
        mids = (self.left[rows] + self.right[rows]) / 2.0
        k = np.polyfit(rows, mids, 1, w=np.sqrt(np.maximum(1, self.width[rows])))
        self.axis_k = k
        # The ground's middle: the trunk's foot lies half its radius above the outline's lowest row.
        self.base = self.bottom - 0.25 * self.trunk_w

    def axis_x(self, y):
        """The axis's column at row y: the crown's line above the crown's bottom; below it the
        trunk runs straight from its foot to there."""
        if y <= self.cb:
            return float(np.polyval(self.axis_k, y))
        top = float(np.polyval(self.axis_k, self.cb))
        f = (y - self.cb) / max(1.0, self.base - self.cb)
        return top + (self.cx0 - top) * min(1.0, f)

    def height(self, y):
        """World height (model pixels) of picture row y."""
        return (self.base - y) / SCALE * TALL

    def at(self, y):
        """The axis's point at picture row y (world pixels: x east, y up, z south)."""
        return SCREEN_RIGHT * ((self.axis_x(y) - self.cx0) / SCALE) + np.array([0.0, self.height(y), 0.0])

    def sheared(self):
        """The crown rows with the axis made straight: each row moved so its axis lies in one column
        (returns the picture and that column)."""
        rows = range(self.top, self.bottom + 1)
        reach_l = max(self.axis_x(y) - self.left[y] for y in rows if self.left[y] >= 0)
        reach_r = max(self.right[y] - self.axis_x(y) for y in rows if self.right[y] >= 0)
        col = int(math.ceil(reach_l)) + 2
        w = col + int(math.ceil(reach_r)) + 2
        out = np.zeros((self.bottom + 1 - self.top, w, 4), np.float32)
        src = Image.fromarray((np.clip(self.rgba, 0, 1) * 255).astype(np.uint8))
        for i, y in enumerate(rows):
            shift = self.axis_x(y) - col
            row = src.crop((0, y, src.width, y + 1)).transform((w, 1), Image.AFFINE, (1, 0, shift, 0, 1, 0), resample=Image.BILINEAR)
            out[i] = np.asarray(row).astype(np.float32)[0] / 255.0
        return out, col


def pine(rgba, tiers_every=8.0, per_tier=7):
    """A pine from its painting: star, branch tiers and trunk; returns (atlas, mesh)."""
    t = Tree(rgba)
    # (The painted light from the upper left evened out across the crown's rows: the model turns,
    # and the scene's sun shades it instead.)
    p = Painting(rgba)
    p.even_light(0.6, rows=(t.top, t.cb))
    t.rgba = p.rgba
    crown, col = t.sheared()
    ch = crown.shape[0]
    half_l = crown[:, :col][:, ::-1]  # (the left half turned: column 0 on the axis)
    half_r = crown[:, col:]
    wl, wr = half_l.shape[1], half_r.shape[1]
    # The atlas: both halves side by side at one height, the bark strip beside them.
    H = pow2(ch, 256, 1024)
    W = pow2(int((wl + wr) * H / ch) + 40, 128, 512)
    bark_w = max(16, W // 16)
    room = W - bark_w - 4
    fx = min(H / ch, room / (wl + wr))
    fy = H / ch
    pl, pr = max(8, int(round(wl * fx))), max(8, int(round(wr * fx)))
    atlas = np.zeros((H, W, 4), np.float32)

    def put(img, x, w, h):
        im = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).resize((w, h), Image.LANCZOS)
        atlas[:h, x:x + w] = np.asarray(im).astype(np.float32) / 255.0

    # (Each half has MARGIN texels of its own axis column in front of it, and its card reaches that far past
    # the axis: the two halves overlap there, so the filtered edge of one never leaves a seam of ground.)
    put(half_l, MARGIN, pl - MARGIN, H)
    put(half_r, pl + 2 + MARGIN, pr - MARGIN, H)
    atlas[:, :MARGIN] = atlas[:, MARGIN:MARGIN + 1]
    atlas[:, pl + 2:pl + 2 + MARGIN] = atlas[:, pl + 2 + MARGIN:pl + 3 + MARGIN]
    # The bark: the trunk's middle columns under the crown (where the trunk shows), opaque.
    tw = max(4, int(t.trunk_w * 0.7))
    y0, y1 = min(t.cb + int((t.bottom - t.cb) * 0.35), t.bottom - 12), t.bottom - int(t.trunk_w * 0.3) - 2
    bark = bark_strip(t, y0, y1, tw)
    put(bark, W - bark_w, bark_w, H)
    atlas = bleed(atlas)
    atlas[..., :3] = np.clip(atlas[..., :3] * GAIN, 0, 1)

    regions = {"l": (0, pl), "r": (pl + 2, pl + 2 + pr), "bark": (W - bark_w, W)}

    def uv(region, u, v):
        """u across the region (0 = the axis), v down the crown rows (0 = the top row)."""
        x0, x1 = regions[region]
        return [(x0 + MARGIN + (x1 - x0 - MARGIN) * u) / W, v]

    mesh = painted.Mesh()
    span_l = wl / SCALE  # world reach of the left half from the axis
    span_r = wr / SCALE
    top_y, cb_y = t.top, t.cb

    def row_v(y):
        return (y - top_y) / ch

    # (Normals mostly to the sky, some outward: the painting carries its own shade.)
    def leafy(out, up=0.8):
        n = np.asarray(out, float) * (1 - up) + np.array([0.0, up, 0.0])
        return n / np.linalg.norm(n)

    # The star: four half-cards, one each quarter turn from the screen's right. (Turned in quarters
    # as placed copies are, two of them face the view, the other two stand edge-on to it; cards
    # between would hang lower on the screen than the crown's painted bottom.)
    for k in range(4):
        a = math.radians(90.0 * k)
        d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
        side = float(np.dot(d, SCREEN_RIGHT))
        right = side > 0.01 or (abs(side) <= 0.01 and k == 1)
        reach = span_r if right else span_l
        reg = "r" if right else "l"
        mu = MARGIN / ((pr if right else pl) - MARGIN)  # (the overlap past the axis, a share of the reach)
        # (Two pieces: the painted trunk and roots below the crown, the crown above; the axis bends
        # where they meet in a picture that leans.)
        for y_lo, y_hi in ((t.bottom, cb_y), (cb_y, top_y)):
            lo, hi = t.at(y_lo), t.at(y_hi)
            q = [lo - d * reach * mu, lo + d * reach, hi + d * reach, hi - d * reach * mu]
            u = [uv(reg, -mu, row_v(y_lo)), uv(reg, 1, row_v(y_lo)), uv(reg, 1, row_v(y_hi)), uv(reg, -mu, row_v(y_hi))]
            n = [leafy(d * 0.5) for _ in q]
            mesh.tri_list(q, n, u, [(0, 1, 2), (0, 2, 3)])
    # The tiers: from the crown's bottom to near the tip.
    h_cb, h_top = t.height(cb_y), t.height(top_y)
    n_tiers = int(np.clip(round((h_top - h_cb) / tiers_every), 3, 12))
    golden = math.radians(137.5)
    for i in range(n_tiers):
        f = (i + 0.5) / n_tiers
        y = cb_y - f * (cb_y - top_y) * 0.92
        yr = int(round(y))
        reach = ((t.axis_x(yr) - t.left[yr]) + (t.right[yr] - t.axis_x(yr))) / 2 / SCALE
        if reach < 1.0:
            continue
        band = (cb_y - top_y) / n_tiers * 1.7  # picture rows the band takes
        b0, b1 = max(top_y, y - band / 2), min(cb_y, y + band / 2)
        across = (b1 - b0) / SCALE * 0.9  # the card's width across (world pixels)
        droop = reach * 0.3
        # (A tip toward the view shows lower by half its reach: no tip lower on the screen than the
        # crown's bottom, so the trunk shows under the crown as painted.)
        lift = max(0.0, h_cb + 0.7 * reach - (t.height(yr) - 0.75 * droop))
        for j in range(per_tier):
            a = golden * i + 2 * math.pi * j / per_tier
            d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
            side = np.cross(np.array([0.0, 1.0, 0.0]), d)
            right = float(np.dot(d, SCREEN_RIGHT)) >= 0
            reg = "r" if right else "l"
            c = t.at(y) + np.array([0.0, droop * 0.25 + lift, 0.0])
            tip = c + d * reach * 0.98 + np.array([0.0, -droop, 0.0])
            q = [c - side * across * 0.25, tip - side * across / 2, tip + side * across / 2, c + side * across * 0.25]
            u = [uv(reg, 0, row_v(b1)), uv(reg, 1, row_v(b1)), uv(reg, 1, row_v(b0)), uv(reg, 0, row_v(b0))]
            n = [leafy(d * 0.6, 0.75) for _ in q]
            mesh.tri_list(q, n, u, [(0, 1, 2), (0, 2, 3)])
    # The trunk: eight sides from the ground into the crown, tapering.
    r0 = t.trunk_w / 2 / SCALE
    ring = []
    # (The trunk ends low in the crown and in a point: a thicker, higher end showed through the
    # needles' gaps as a thin stick, and above a thin crown's top.)
    hs = [0.0, h_cb, h_cb + (h_top - h_cb) * 0.2]
    rs = [r0 * 0.6, r0 * 0.45, r0 * 0.03]  # (inside the painted trunk's cards: it fills them seen aslant)
    ys = [t.base, cb_y, cb_y - (cb_y - top_y) * 0.2]
    pts, nor, tuv, faces = [], [], [], []
    sides = 8
    for level, (h, r, yy) in enumerate(zip(hs, rs, ys)):
        centre = SCREEN_RIGHT * ((t.axis_x(yy) - t.cx0) / SCALE) + np.array([0.0, h, 0.0])
        for s in range(sides + 1):
            a = 2 * math.pi * s / sides
            d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
            pts.append(centre + d * r)
            n = d + np.array([0.0, 0.6, 0.0])  # (lit as the painted bark is: the crown shades it already)
            nor.append(n / np.linalg.norm(n))
            # (The bark's painting across the trunk, the back mirrored from the front.)
            tuv.append(uv("bark", 0.5 + 0.5 * math.cos(a), [1.0, 0.45, 0.0][level]))
    m = sides + 1
    for level in range(len(hs) - 1):
        for s in range(sides):
            i0, i1, j0, j1 = level * m + s, level * m + s + 1, (level + 1) * m + s, (level + 1) * m + s + 1
            faces += [(i0, i1, j0), (i1, j1, j0)]
    mesh.tri_list(pts, nor, tuv, faces)
    return Atlas(padded(atlas, mesh)), mesh


# ------------------------------------------------------------------ the oak (a study)


def leaf_patch(crown, cx, cy, r, rng, unwhite=False):
    """A round piece of the crown's paint at (cx, cy), radius r (picture pixels), its edge ragged:
    further out only the brighter leaves stay, so a card of it ends in leaves, not in a circle."""
    h, w = crown.shape[:2]
    y0, y1, x0, x1 = max(0, cy - r), min(h, cy + r), max(0, cx - r), min(w, cx + r)
    piece = np.zeros((2 * r, 2 * r, 4), np.float32)
    piece[y0 - (cy - r):y1 - (cy - r), x0 - (cx - r):x1 - (cx - r)] = crown[y0:y1, x0:x1]
    yy, xx = np.mgrid[0:2 * r, 0:2 * r]
    d = np.hypot(yy - r + 0.5, xx - r + 0.5) / r
    d = d * (0.9 + 0.2 * rng.random(d.shape))
    lum = piece[..., :3] @ np.array([0.3, 0.59, 0.11])
    keep = (d < 0.6) | ((d < 1.0) & (lum > 0.10 + 0.45 * (d - 0.6)))
    keep &= piece[..., 3] > 0.5
    if unwhite:
        # (A birch's crown has pale boughs in it: bark is no leaf, a card of it would hang as a white flake.)
        mx, mn = piece[..., :3].max(-1), piece[..., :3].min(-1)
        keep &= ~((mx > 0.45) & (mx - mn < 0.45 * mx + 0.02) & (piece[..., 1] < piece[..., 0] * 1.25 + 0.12))
    # (Without the lone specks the rule leaves: opened by three pixels.)
    m = Image.fromarray((keep * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(3)).filter(ImageFilter.MaxFilter(3))
    piece[..., 3] = np.where(np.asarray(m) > 0, piece[..., 3], 0.0)
    return piece


def oak(rgba, clumps=18, seed=7, reach=0.55, bright=1.04, grow=1.0, shell=0.78, boughs=5, gap=0.0, unwhite=False, thick=1.0):
    """A broad-leaved tree from its painting: the painting itself as a star of four half-cards
    (from the front the painted outline, trunk and first boughs), a trunk and boughs of eight and
    five sides running up into the crown, and the crown's mass as clumps of leaves (each three
    crossed cards and one lying over them, of patches cut from the painted crown), set round the
    crown's middle as the painting's own clumps are, each shaded by the sun on its own side.

    The knobs of a lighter or barer tree: `reach` (how far the boughs run out, in parts of the crown's half width: a tree with pale bark
    shows them wherever they end), `bright` (the leaf patches' paint), `grow` (the clumps' size), `shell` (their distance from the
    middle), `boughs` (their number), `gap` (the share of the clumps left out on the camera's side, so the painted boughs on the star show), `unwhite` (no pale
    bark in the leaf patches), `thick` (the alpha of the painted star's thin parts raised: a bare tree's twigs are a pixel or two
    wide and filtering the picture down would thin them under the cut at one half)."""
    rng = np.random.default_rng(seed)
    t = Tree(rgba)
    p = Painting(rgba)
    p.even_light(0.5, rows=(t.top, t.cb))
    t.rgba = p.rgba
    full, col = t.sheared()
    ch = full.shape[0]
    half_l = full[:, :col][:, ::-1]
    half_r = full[:, col:]
    wl, wr = half_l.shape[1], half_r.shape[1]
    H = pow2(ch, 256, 1024)
    W = pow2(int((wl + wr) * H / ch) + H // 4 + 24, 256, 1024)
    pw = H // 4  # the leaf patches: a column of four squares
    room = W - pw - 24
    fx = min(H / ch, room / (wl + wr))
    pl, pr = max(8, int(round(wl * fx))), max(8, int(round(wr * fx)))
    atlas = np.zeros((H, W, 4), np.float32)

    def put(img, x, y, w, h):
        im = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).resize((w, h), Image.LANCZOS)
        atlas[y:y + h, x:x + w] = np.asarray(im).astype(np.float32) / 255.0

    put(half_l, MARGIN, 0, pl - MARGIN, H)
    put(half_r, pl + 2 + MARGIN, 0, pr - MARGIN, H)
    atlas[:, :MARGIN] = atlas[:, MARGIN:MARGIN + 1]  # (the margin: see the pine)
    atlas[:, pl + 2:pl + 2 + MARGIN] = atlas[:, pl + 2 + MARGIN:pl + 3 + MARGIN]
    bark_x = pl + pr + 6
    tw = max(4, int(t.trunk_w * 0.7))
    y0, y1 = t.cb + (t.bottom - t.cb) * 2 // 5, t.bottom - int(t.trunk_w * 0.3) - 2
    bark = bark_strip(t, y0, y1, tw)
    put(bark, bark_x, 0, 12, H)
    # Leaf patches from inside the crown (where it is leaves all round: no sky in them).
    crown = t.rgba[t.top:t.cb]
    # (A small crown has less room inside it: the erosion follows its size.)
    ker = max(5, min(31, (min(crown.shape[:2]) // 5) | 1))
    inner = np.asarray(Image.fromarray(((crown[..., 3] > 0.5) * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(ker))) > 0
    pts = np.argwhere(inner)
    if len(pts) == 0:
        pts = np.argwhere(crown[..., 3] > 0.5)
    # (A patch as large as a clump is in the world: the leaves keep the painting's size.)
    r = int(max(12, min(max(wl, wr) * 0.9 * 0.34, crown.shape[0] / 5)))
    # (The leafiest places first: green and bright, no boughs or dark gaps in them.)
    sample = pts[rng.permutation(len(pts))[:400]]

    def leafy_score(y, x):
        q = crown[max(0, y - r // 2):y + r // 2, max(0, x - r // 2):x + r // 2]
        c = q[..., :3][q[..., 3] > 0.5]
        if len(c) == 0:
            return -1.0
        return float((c[:, 1] - 0.5 * (c[:, 0] + c[:, 2])).mean() + 0.3 * c[:, 1].mean())

    # (Not the leafiest places, which come out pale: those nearest the crown's middling leaf.)
    scores = np.array([leafy_score(*q) for q in sample])
    mid = float(np.median(scores[scores > -1]))
    order = sorted(range(len(sample)), key=lambda i: abs(scores[i] - mid))
    pts = sample
    chosen = []
    for i in order:
        y, x = pts[i]
        if all(abs(y - cy) + abs(x - cx) > 2 * r for cy, cx in chosen):
            chosen.append((y, x))
        if len(chosen) == 4:
            break
    patches = []
    seen = crown[crown[..., 3] > 0.5][:, :3] @ np.array([0.3, 0.59, 0.11])
    for k, (y, x) in enumerate(chosen):
        patch = leaf_patch(crown, int(x), int(y), r, rng, unwhite)
        # (Each patch as bright as the painted crown on the whole: the light it gets in the scene comes on top.)
        have = patch[..., 3] > 0.5
        if have.any():
            lum = float((patch[..., :3][have] @ np.array([0.3, 0.59, 0.11])).mean())
            patch[..., :3] *= float(np.clip(seen.mean() * 0.95 / max(lum, 1e-3), 0.7, 1.3))
        put(patch, W - pw, k * pw, pw, pw)
        patches.append((W - pw, k * pw))
    atlas = bleed(atlas)
    if thick != 1.0:
        atlas[..., 3] = np.clip(atlas[..., 3] * thick, 0, 1)
    # (A crown of clumps shades itself more than a pine's tiers: its paint a little brighter.)
    atlas[..., :3] = np.clip(atlas[..., :3] * GAIN * bright, 0, 1)
    mesh = painted.Mesh()
    top_y, cb_y = t.top, t.cb
    up = np.array([0.0, 1.0, 0.0])

    def huv(reg, u, y):
        x0, x1 = (0, pl) if reg == "l" else (pl + 2, pl + 2 + pr)
        return [(x0 + MARGIN + (x1 - x0 - MARGIN) * u) / W, (y - top_y) / ch]

    span = {"l": wl / SCALE, "r": wr / SCALE}
    # The painting's star (as a pine's): the trunk and boughs below, the crown above.
    for k in range(4):
        a = math.radians(90.0 * k)
        d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
        side = float(np.dot(d, SCREEN_RIGHT))
        reg = "r" if side > 0.01 or (abs(side) <= 0.01 and k == 1) else "l"
        for ya, yb in ((t.bottom, cb_y), (cb_y, top_y)):
            lo, hi = t.at(ya), t.at(yb)
            mu = MARGIN / ((pr if reg == "r" else pl) - MARGIN)
            q = [lo - d * span[reg] * mu, lo + d * span[reg], hi + d * span[reg], hi - d * span[reg] * mu]
            n = (up * 0.8 + d * 0.2)
            n = n / np.linalg.norm(n)
            mesh.tri_list(q, [n] * 4, [huv(reg, -mu, ya), huv(reg, 1, ya), huv(reg, 1, yb), huv(reg, -mu, yb)], [(0, 1, 2), (0, 2, 3)])
    # The crown's measures (world pixels): its middle and reach.
    h_cb, h_top = t.height(cb_y), t.height(top_y)
    mid_h = h_cb + (h_top - h_cb) * 0.5
    rx = max(span["l"], span["r"]) * 0.9
    ry = (h_top - h_cb) * 0.5
    centre = t.at(int((cb_y + top_y) / 2))
    centre[1] = mid_h

    def tube(a, b, ra, rb, sides, v0, v1):
        """A tapering tube of bark from a to b."""
        axis = (b - a) / np.linalg.norm(b - a)
        ref = np.array([1.0, 0.0, 0.0]) if abs(axis[0]) < 0.9 else np.array([0.0, 0.0, 1.0])
        e1 = np.cross(axis, ref)
        e1 /= np.linalg.norm(e1)
        e2 = np.cross(axis, e1)
        pts, nor, uvs, faces = [], [], [], []
        for end, (c, rr, v) in enumerate(((a, ra, v0), (b, rb, v1))):
            for s in range(sides + 1):
                th = 2 * math.pi * s / sides
                dd = e1 * math.cos(th) + e2 * math.sin(th)
                pts.append(c + dd * rr)
                nn = dd + up * 0.3
                nor.append(nn / np.linalg.norm(nn))
                uvs.append([(bark_x + 12 * (0.5 + 0.5 * math.cos(th))) / W, v])
        m = sides + 1
        for s in range(sides):
            faces += [(s, s + 1, m + s), (s + 1, m + s + 1, m + s)]
        mesh.tri_list(pts, nor, uvs, faces)

    r0 = t.trunk_w / 2 / SCALE
    fork = t.at(cb_y) + up * 2.0
    tube(np.array([0.0, -1.0, 0.0]), fork, r0 * 0.75, r0 * 0.6, 8, 1.0, 0.4)
    # The first boughs: from the fork up and out toward the clumps of the lower crown.
    golden = math.radians(137.5)
    for i in range(boughs):
        a = golden * i + 0.4
        d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
        tip = centre + d * rx * reach + up * (ry * (0.1 + 0.15 * (i % 3)))
        tube(fork, tip, r0 * 0.25, r0 * 0.08, 5, 0.4, 0.0)
    # The clumps: round the crown's middle on an uneven shell, the lower ones further out.
    for i in range(clumps):
        if i == 0:
            c = centre + up * ry * 0.7
            size = rx * 0.3 * grow
        else:
            a = golden * i + 0.25 * rng.random()
            z = 0.75 - 1.25 * (i / clumps) + 0.15 * rng.random()  # from the top down
            rr = math.sqrt(max(0.05, 1 - min(0.95, z * z)))
            d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
            c = centre + d * rx * shell * rr * (0.9 + 0.2 * rng.random()) + up * ry * 0.72 * z
            size = rx * grow * (0.22 + 0.07 * rng.random())
            if gap and float(np.dot(d, VIEW)) > 1.0 - 2.0 * gap and z < 0.6:
                continue  # (on the camera's side the painted star shows)
        out = c - centre
        out = out / max(1e-6, np.linalg.norm(out))
        px, py = patches[i % len(patches)]
        u0, v0, u1, v1 = px / W, py / H, (px + pw) / W, (py + pw) / H
        quv = [[u0, v1], [u1, v1], [u1, v0], [u0, v0]]
        k4 = int(rng.integers(4))
        quv = quv[k4:] + quv[:k4]  # (turned by a quarter, so the clumps differ)
        nrm = out * 0.2 + up * 0.8
        nrm = nrm / np.linalg.norm(nrm)
        turn = rng.random() * math.pi
        for k in range(3):
            a = turn + math.pi * k / 3
            dd = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
            q = [c - dd * size - up * size * 0.8, c + dd * size - up * size * 0.8, c + dd * size + up * size * 0.8, c - dd * size + up * size * 0.8]
            mesh.tri_list(q, [nrm] * 4, quv, [(0, 1, 2), (0, 2, 3)])
        # (One lying over them, a little tipped toward the outside: the clump seen from above.)
        e1 = SCREEN_RIGHT * math.cos(turn) + VIEW * math.sin(turn)
        e2 = np.cross(up, e1)
        lift = c + up * size * 0.35
        tip = out * 0.3
        q = [lift + (-e1 - e2) * size + tip * size * -0.5, lift + (e1 - e2) * size, lift + (e1 + e2) * size + tip * size * 0.5, lift + (-e1 + e2) * size]
        mesh.tri_list(q, [nrm] * 4, quv, [(0, 1, 2), (0, 2, 3)])
    return Atlas(padded(atlas, mesh)), mesh


# ------------------------------------------------------------------ the stump


class Painting(painted.Picture):
    """A frame of a painting given as pixels (`painted.Picture` reads its own folder)."""

    def __init__(self, rgba):
        self.rgba = rgba
        self.scale = SCALE
        self.mask = self.rgba[:, :, 3] > 0.5
        self.anchor = None


def stump(rgba, segments=10):
    """A stump from its painting: a turned shape of its body (the top's cut face a cap), the roots
    below a crossed cut-out card."""
    pic = Painting(rgba)
    lo, hi = pic.rows()
    widths = np.array([pic.half_width(y) for y in range(lo, hi + 1)])
    body = float(np.median(widths[: max(3, len(widths) // 2)]))
    # Where the roots begin: going down, the first row half again as wide as the body.
    root_top = hi
    for y in range(lo + len(widths) // 3, hi + 1):
        if pic.half_width(y) > body * 1.35:
            root_top = y
            break
    pic.even_light(0.5)
    s = SCALE
    # The ground's middle: the outline's lowest row is the front of the base's circle (the body's
    # radius: the roots spread wider than the stump stands).
    base = hi - 0.5 * body * s
    cols = [pic.span(y) for y in range(root_top - 6, root_top)]
    cx = float(np.mean([(c[0] + c[1] + 1) / 2 for c in cols if c]))
    pic.anchor = np.array([cx, base])
    # The cut face: the outline's highest row is the back of its circle.
    rt = pic.half_width(lo + 1)
    for _ in range(4):
        rt = pic.half_width(lo + int(round(0.5 * rt * s)))
    top_row = lo + 0.5 * rt * s
    rings = []
    y = base
    while y >= top_row:
        rings.append(((base - y) / (COS30 * s), min(pic.half_width(round(y)), body * 1.15)))
        y -= 3 * s
    rings.append(((base - top_row) / (COS30 * s), rt))
    rings[0] = (0.0, rings[0][1])
    mesh = painted.Mesh()
    painted.ring_mesh(pic, mesh, rings, segments)
    # The roots: the picture's rows from a little above where they begin to the ground, a crossed
    # cut-out card standing on the ground.
    cols = np.where(pic.mask[root_top - 4:hi + 1].any(0))[0]
    box = (int(cols.min()), root_top - 4 - int(body * s * 0.4), int(cols.max()) + 1, hi + 1)
    pic.anchor = np.array([cx, float(hi + 1)])
    painted.card_mesh(pic, mesh, box, crossed=True)
    return pic, mesh


# ------------------------------------------------------------------ the reeds


def reeds(rgba, cards=8, light=0.87, pad=False, edge=2.0):
    """Reeds: a star of upright half-cards round the middle (as a pine's crown), each the picture's
    left or right half with its inner edge on the axis, so from every side the clump shows its
    painted fan; the cards' tops lean a little outward."""
    pic = Painting(rgba)
    lo, hi = pic.rows()
    pic.even_light(0.5)
    cols = np.where(pic.mask.any(0))[0]
    foot = np.where(pic.mask[hi - 3:hi + 1].any(0))[0]
    cx = int(round((foot.min() + foot.max() + 1) / 2))
    x0, x1 = int(cols.min()), int(cols.max()) + 1
    half_l = pic.rgba[lo:hi + 1, x0:cx][:, ::-1]
    half_r = pic.rgba[lo:hi + 1, cx:x1]
    h = hi + 1 - lo
    H = pow2(h, 64, 512)
    W = pow2(half_l.shape[1] + half_r.shape[1] + 2, 64, 512)
    f = W / (half_l.shape[1] + half_r.shape[1] + 2)
    pl = int(half_l.shape[1] * f)
    atlas = np.zeros((H, W, 4), np.float32)
    for img, x, w in ((half_l, 0, pl), (half_r, pl + 2, W - pl - 2)):
        im = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).resize((w, H), Image.LANCZOS)
        atlas[:, x:x + w] = np.asarray(im).astype(np.float32) / 255.0
    atlas = bleed(atlas)
    # (Upright cards facing the sky are lit fully: less than a tree's crown, which shades itself.)
    atlas[..., :3] = np.clip(atlas[..., :3] * GAIN * light, 0, 1)
    regions = {"l": (0, pl), "r": (pl + 2, W)}
    reach = {"l": (cx - x0) / SCALE, "r": (x1 - cx) / SCALE}
    tall = h / SCALE * TALL
    mesh = painted.Mesh()
    up = np.array([0.0, 1.0, 0.0])
    for k in range(cards):
        a = 2 * math.pi * k / cards
        d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
        if abs(math.sin(a)) > edge:
            continue  # (a card that points at the camera is a sliver: left out where the view is fixed, as in a plant seen from one side)
        side = float(np.dot(d, SCREEN_RIGHT))
        reg = "r" if side > 0.01 or (abs(side) <= 0.01 and k == 2) else "l"
        u0, u1 = regions[reg][0] / W, regions[reg][1] / W
        w = reach[reg]
        q = [np.zeros(3), d * w, d * w * 1.1 + up * tall, up * tall]
        n = up * 0.9 + d * 0.1
        n = n / np.linalg.norm(n)
        mesh.tri_list(q, [n] * 4, [[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 0.0]], [(0, 1, 2), (0, 2, 3)])
    if pad:  # (A plant that is wide, not tall: the cards that stand edge-on to the view must not draw as a dark band, see `padded`.)
        atlas = padded(atlas, mesh)
    return Atlas(atlas), mesh


SPRUCE = dict(gain=np.array([1.42, 1.38, 1.06]), up=0.30, trunk_top=0.4)
UP = np.array([0.0, 1.0, 0.0])


def spruce(rgba):
    """A spruce: the painting itself on a crossed star of half-cards, and a real trunk up into the crown (64 triangles).
    Colours brightened and warmed (SPRUCE gain) to the painting's own."""
    cfg = SPRUCE
    t = Tree(rgba)
    p = Painting(rgba)
    p.even_light(0.6, rows=(t.top, t.cb))
    t.rgba = p.rgba
    crown, col = t.sheared()
    ch = crown.shape[0]
    half_l = crown[:, :col][:, ::-1]
    half_r = crown[:, col:]
    wl, wr = half_l.shape[1], half_r.shape[1]
    H = pow2(ch, 256, 1024)
    W = pow2(int((wl + wr) * H / ch) + 40, 128, 512)
    bark_w = max(16, W // 16)
    room = W - bark_w - 4
    fx = min(H / ch, room / (wl + wr))
    pl, pr = max(8, int(round(wl * fx))), max(8, int(round(wr * fx)))
    atlas = np.zeros((H, W, 4), np.float32)

    def put(img, x, w, h):
        im = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).resize((w, h), Image.LANCZOS)
        atlas[:h, x:x + w] = np.asarray(im).astype(np.float32) / 255.0

    put(half_l, MARGIN, pl - MARGIN, H)
    put(half_r, pl + 2 + MARGIN, pr - MARGIN, H)
    atlas[:, :MARGIN] = atlas[:, MARGIN:MARGIN + 1]
    atlas[:, pl + 2:pl + 2 + MARGIN] = atlas[:, pl + 2 + MARGIN:pl + 3 + MARGIN]
    tw = max(4, int(t.trunk_w * 0.7))
    y0, y1 = min(t.cb + int((t.bottom - t.cb) * 0.35), t.bottom - 12), t.bottom - int(t.trunk_w * 0.3) - 2
    bark = bark_strip(t, y0, y1, tw)
    put(bark, W - bark_w, bark_w, H)
    atlas = bleed(atlas)
    x = np.power(np.clip(atlas[..., :3], 0, 1), 1.18) * cfg["gain"] * 1.32
    x = np.where(x < 0.33, x, 0.33 + (x - 0.33) * 0.45)  # (the painting's pale tips and leader come out bleached once lit: held back)
    atlas[..., :3] = np.clip(x, 0, 1)
    atlas[:, W - bark_w:, :3] *= 0.62  # (the bark as dark as the painted trunk)
    regions = {"l": (0, pl), "r": (pl + 2, pl + 2 + pr), "bark": (W - bark_w, W)}

    def uv(region, u, vv):
        x0, x1 = regions[region]
        return [(x0 + MARGIN + (x1 - x0 - MARGIN) * u) / W, vv]

    mesh = painted.Mesh()
    span_l, span_r = wl / SCALE, wr / SCALE
    top_y, cb_y = t.top, t.cb

    def row_v(y):
        return (y - top_y) / ch

    up = cfg["up"]

    def leafy(out, upn=None):
        upn = up if upn is None else upn
        n = np.asarray(out, float) * (1 - upn) + UP * upn
        return n / np.linalg.norm(n)

    # the star: four cards, each in two pieces (above and below the crown's base)
    angles = [90.0 * k for k in range(4)]
    for k, deg in enumerate(angles):
        a = math.radians(deg)
        d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
        side = float(np.dot(d, SCREEN_RIGHT))
        right = side > 0.01 or (abs(side) <= 0.01 and k == 1)
        reach = span_r if right else span_l
        reg = "r" if right else "l"
        mu = MARGIN / ((pr if right else pl) - MARGIN)
        for y_lo, y_hi in ((t.bottom, cb_y), (cb_y, top_y)):
            lo, hi = t.at(y_lo), t.at(y_hi)
            q = [lo - d * reach * mu, lo + d * reach, hi + d * reach, hi - d * reach * mu]
            u = [uv(reg, -mu, row_v(y_lo)), uv(reg, 1, row_v(y_lo)), uv(reg, 1, row_v(y_hi)), uv(reg, -mu, row_v(y_hi))]
            mesh.tri_list(q, [leafy(d * 0.5) for _ in q], u, [(0, 1, 2), (0, 2, 3)])
    h_cb, h_top = t.height(cb_y), t.height(top_y)
    # trunk
    r0 = t.trunk_w / 2 / SCALE
    tt = cfg["trunk_top"]
    top_row = cb_y - (cb_y - top_y) * tt
    hs = [0.0, h_cb, h_cb + (h_top - h_cb) * tt * 0.5, h_cb + (h_top - h_cb) * tt]
    rs = [r0 * 0.55, r0 * 0.4, r0 * 0.2, r0 * 0.04]
    ys = [t.base, cb_y, cb_y - (cb_y - top_y) * tt * 0.5, top_row]
    pts, nor, tuv, faces = [], [], [], []
    sides = 8
    for level, (h, r, yy) in enumerate(zip(hs, rs, ys)):
        centre = SCREEN_RIGHT * ((t.axis_x(yy) - t.cx0) / SCALE) + np.array([0.0, h, 0.0])
        for s in range(sides + 1):
            a = 2 * math.pi * s / sides
            d = SCREEN_RIGHT * math.cos(a) + VIEW * math.sin(a)
            pts.append(centre + d * r)
            n = d + np.array([0.0, 0.6, 0.0])
            nor.append(n / np.linalg.norm(n))
            tuv.append(uv("bark", 0.5 + 0.5 * math.cos(a), [1.0, 0.6, 0.3, 0.0][level]))
    m = sides + 1
    for level in range(len(hs) - 1):
        for s in range(sides):
            i0, i1, j0, j1 = level * m + s, level * m + s + 1, (level + 1) * m + s, (level + 1) * m + s + 1
            faces += [(i0, i1, j0), (i1, j1, j0)]
    mesh.tri_list(pts, nor, tuv, faces)
    return Atlas(padded(atlas, mesh)), mesh


# ------------------------------------------------------------------ the props

# Each prop: (its painting, frame width, the tree model's builder; whether frame 1 is its stump).
# The spruces are in SPRUCES (a painting on cards, a trunk), the oaks in OAKS.
PINES = {
    "big_pine": ("big_pine.png", 774, True),
    "big_pine_slim": ("big_pine_slim.png", 774, True),
    "big_pine_broad": ("big_pine_broad.png", 946, True),
    "big_pine_tall": ("big_pine_tall.png", 774, True),
    "big_pine_young": ("big_pine_young.png", 464, True),
    "big_pine_crooked": ("big_pine_crooked.png", 776, True),
    "big_pine_dense": ("big_pine_dense.png", 884, True),
    "pine_tree": ("pine_tree.png", 294, True),
    "pine_tree_slim": ("pine_tree_slim.png", 294, True),
    "pine_tree_broad": ("pine_tree_broad.png", 362, True),
    "pine_tree_tall": ("pine_tree_tall.png", 294, True),
    "pine_tree_crooked": ("pine_tree_crooked.png", 296, True),
    "pine_tree_dense": ("pine_tree_dense.png", 338, True),
    "small_pine": ("small_pine.png", 168, False),
    "small_pine_slim": ("small_pine_slim.png", 138, False),
    "small_pine_broad": ("small_pine_broad.png", 206, False),
    "small_pine_tall": ("small_pine_tall.png", 160, False),
    "snowy_pine": ("snowy_pine.png", 472, False),
    "snowy_small_pine": ("snowy_small_pine.png", 194, False),
}
SPRUCES = {"spruce": ("spruce.png", 746, True), "spruce_young": ("spruce_young.png", 348, True)}
REEDS = {"reeds": ("reeds.png", 192)}
# The oaks (their sheets' frame sizes: width, height; every one has a stump in frame 1). The dead oak
# (no leaves to make clumps of) stays a picture.
OAKS = {
    "big_oak": ("big_oak.png", 886, 1024),
    "big_oak_slim": ("big_oak_slim.png", 886, 1026),
    "big_oak_broad": ("big_oak_broad.png", 1076, 1020),
    "big_oak_tall": ("big_oak_tall.png", 886, 1175),
    "big_oak_young": ("big_oak_young.png", 532, 614),
    "big_oak_lopsided": ("big_oak_lopsided.png", 1248, 1020),
    "oak_tree": ("oak_tree.png", 358, 490),
    "oak_tree_slim": ("oak_tree_slim.png", 358, 492),
    "oak_tree_broad": ("oak_tree_broad.png", 438, 492),
    "oak_tree_tall": ("oak_tree_tall.png", 358, 568),
    "oak_tree_young": ("oak_tree_young.png", 214, 294),
    "oak_tree_lopsided": ("oak_tree_lopsided.png", 508, 492),
    "autumn_oak": ("autumn_oak.png", 894, 1024),
}

# The trees that were pictures until 0.42 (sheets under `textures/painted/` of a project: the example's, see the docstring), made the
# oak's way. id: (picture, frame width, frame height, oak()'s knobs, the second frame's state and the model's name for it).
# A birch's crown is light, its bark pale (so its boughs end inside the clumps and the painted boughs on the star show); a dead tree has
# no leaves to cut clumps from (the star, the trunk and boughs of the painting); an apple tree's second frame is the tree picked bare.
BIRCH = dict(clumps=32, seed=7, boughs=0, bright=1.0, grow=0.8, shell=0.95, gap=0.3, unwhite=True)
APPLE = dict(clumps=18, seed=7, gap=0.35, bright=1.1, grow=0.9)
BARE = dict(clumps=0, seed=7, thick=1.8, boughs=0, bright=1.1)
LATER = {
    "birch": ("birch.png", 766, 1000, BIRCH, "stump"),
    "birch_young": ("birch_young.png", 358, 480, dict(BIRCH, clumps=22), "stump"),
    "dead_oak": ("dead_oak.png", 816, 960, BARE, "stump"),
    "dead_leaf": ("dead_leaf.png", 804, 960, BARE, "stump"),
    "dead_young": ("dead_young.png", 342, 460, BARE, "stump"),
    "apple_tree": ("apple_tree.png", 604, 736, APPLE, "picked"),
    "apple_tree_slim": ("apple_tree_slim.png", 488, 738, dict(APPLE, clumps=14), "picked"),
    "apple_tree_broad": ("apple_tree_broad.png", 740, 738, dict(APPLE, clumps=22), "picked"),
    "apple_tree_tall": ("apple_tree_tall.png", 570, 856, APPLE, "picked"),
    "herb_bush": ("herb_bush.png", 258, 184, dict(cards=16, light=0.8, pad=True, edge=0.5), "picked"),  # a plant: the reeds' fan of cut-out cards
}


def made(out_dir, model_id, built):
    pic, mesh = built
    path = os.path.join(out_dir, model_id + ".glb")
    painted.write_glb(path, mesh, pic)
    lo, hi = mesh.bounds()
    return dict(model=model_id, triangles=mesh.triangles(), height=round(float(hi[1]), 1), width=round(float(hi[0] - lo[0]), 1), depth=round(float(hi[2] - lo[2]), 1))


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    library, out_dir = sys.argv[1], sys.argv[2]
    only = sys.argv[3:]
    os.makedirs(out_dir, exist_ok=True)
    report = {}
    for prop, (file, fw, has_stump) in PINES.items():
        if only and prop not in only:
            continue
        sheet = os.path.join("sprites", "painted", file)
        models = [dict(state="", **made(out_dir, prop + "_3d", pine(frame_of(library, sheet, fw, 0))))]
        if has_stump:
            models.append(dict(state="stump", **made(out_dir, prop + "_stump_3d", stump(frame_of(library, sheet, fw, 1)))))
        report[prop] = models
        print(prop, json.dumps(models))
    for prop, (file, fw, has_stump) in SPRUCES.items():
        if only and prop not in only:
            continue
        sheet = os.path.join("sprites", "painted", file)
        models = [dict(state="", **made(out_dir, prop + "_3d", spruce(frame_of(library, sheet, fw, 0)))),
                  dict(state="stump", **made(out_dir, prop + "_stump_3d", stump(frame_of(library, sheet, fw, 1))))]
        report[prop] = models
        print(prop, json.dumps(models))
    for prop, (file, fw) in REEDS.items():
        if only and prop not in only:
            continue
        report[prop] = [dict(state="", **made(out_dir, prop + "_3d", reeds(frame_of(library, os.path.join("sprites", "painted", file), fw, 0))))]
        print(prop, json.dumps(report[prop]))
    for prop, (file, fw, fh) in OAKS.items():
        if only and prop not in only:
            continue
        sheet = os.path.join("sprites", "painted", file)
        models = [dict(state="", **made(out_dir, prop + "_3d", oak(frame_of(library, sheet, fw, 0, fh)))),
                  dict(state="stump", **made(out_dir, prop + "_stump_3d", stump(frame_of(library, sheet, fw, 1, fh))))]
        report[prop] = models
        print(prop, json.dumps(models))
    for prop, (file, fw, fh, knobs, state) in LATER.items():
        if only and prop not in only:
            continue
        sheet = os.path.join("textures", "painted", file)
        build = reeds if "cards" in knobs else oak
        models = [dict(state="", **made(out_dir, prop + "_3d", build(frame_of(library, sheet, fw, 0, fh), **knobs)))]
        second = stump(frame_of(library, sheet, fw, 1, fh)) if state == "stump" else build(frame_of(library, sheet, fw, 1, fh), **knobs)
        models.append(dict(state=state, **made(out_dir, "%s_%s_3d" % (prop, state), second)))
        report[prop] = models
        print(prop, json.dumps(models))
    path = os.path.join(out_dir, "report.json")
    old = json.load(open(path)) if os.path.exists(path) else {}
    old.update(report)
    with open(path, "w") as f:
        json.dump(old, f, indent=1)


if __name__ == "__main__":
    main()
