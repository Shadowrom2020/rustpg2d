#!/usr/bin/env python3
"""The *Leather* UI skin's pictures, made from two painted originals (Pillow, NumPy).

    scripts/art/ui/leather_skin.py ORIGINALS OUT

ORIGINALS holds the two pictures painted for it (Meshy, text to image, Nano Banana 2, 2026-12-03;
copies in the maintainer's Meshy folder):
  frame.png   a window: dark tooled leather in a thin iron border with brass rivets (1024 x 1024)
  button.png  a button: dark leather in a thin bronze frame with iron corners (1376 x 768)
OUT gets
  ui_leather.png        the window frame, 1024 x 1024 (panels, the dialog box, the HUD)
  ui_leather_parts.png  512 x 256 cells: 0 button, 1 button under the pointer, 2 the selection
                        marker, 3 a bar's frame, 4 a plate (the speaker's name, toasts),
                        5 a section (a panel inside a window: a bronze edge on shaded leather)
Each picture is cut to its frame; the background left beside the button's bevelled corners is made
see-through.
"""

import sys

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

# Where the frames lie in the originals (left, top, right, bottom).
FRAME_BOX = (52, 51, 970, 966)
BUTTON_BOX = (64, 76, 1308, 694)
CELL = (512, 256)


def clear_outside(im, threshold):
    """Makes the background left at the picture's edges see-through: dark pixels connected to the
    border within a band of 6 % of the size (the corners' bevels), softened by a pixel."""
    a = np.asarray(im.convert("RGB")).astype(np.float32)
    lum = a.mean(axis=2)
    h, w = lum.shape
    band = int(min(w, h) * 0.06)
    dark = lum < threshold
    outside = np.zeros((h, w), bool)
    stack = [(y, x) for x in range(w) for y in (0, h - 1)] + [(y, x) for y in range(h) for x in (0, w - 1)]
    while stack:
        y, x = stack.pop()
        if outside[y, x] or not dark[y, x]:
            continue
        if min(x, y, w - 1 - x, h - 1 - y) > band:
            continue
        outside[y, x] = True
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            ny, nx = y + dy, x + dx
            if 0 <= ny < h and 0 <= nx < w and not outside[ny, nx]:
                stack.append((ny, nx))
    alpha = Image.fromarray(np.where(outside, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.8))
    out = im.convert("RGBA")
    out.putalpha(alpha)
    return out


def frame(src):
    im = Image.open(src).convert("RGB").crop(FRAME_BOX).resize((1024, 1024), Image.LANCZOS)
    # (A little darker in the middle: light text on it reads better.)
    a = np.asarray(im).astype(np.float32)
    yy, xx = np.mgrid[0:1024, 0:1024]
    d = np.maximum(np.abs(xx - 511.5), np.abs(yy - 511.5)) / 511.5
    shade = np.clip((0.82 - d) / 0.25, 0.0, 1.0) * 0.18
    a *= (1.0 - shade)[..., None]
    # (Cut to the iron's square outer edge: nothing of the background is left.)
    return Image.fromarray(a.clip(0, 255).astype(np.uint8)).convert("RGBA")


def button(src):
    im = Image.open(src).convert("RGB").crop(BUTTON_BOX).resize(CELL, Image.LANCZOS)
    return clear_outside(im, 22)


def hover(btn):
    """The button under the pointer: the leather lit warmer from the middle."""
    rgb = btn.convert("RGB")
    lit = ImageEnhance.Brightness(rgb).enhance(1.35)
    a = np.asarray(lit).astype(np.float32)
    w, h = CELL
    yy, xx = np.mgrid[0:h, 0:w]
    glow = np.clip(1.0 - np.hypot((xx - w / 2) / (w / 2), (yy - h / 2) / (h / 2)), 0.0, 1.0) ** 1.5
    a[..., 0] += glow * 38
    a[..., 1] += glow * 20
    out = Image.fromarray(a.clip(0, 255).astype(np.uint8)).convert("RGBA")
    out.putalpha(btn.getchannel("A"))
    return out


def marker():
    """The selection marker: a warm see-through glow with thin bronze lines along its top and
    bottom and a brighter bead at either end."""
    w, h = CELL
    a = np.zeros((h, w, 4), np.float32)
    yy, xx = np.mgrid[0:h, 0:w]
    edge_x = np.clip(np.minimum(xx, w - 1 - xx) / 48.0, 0.0, 1.0)
    edge_y = np.clip(np.minimum(yy, h - 1 - yy) / 40.0, 0.0, 1.0)
    a[..., 0], a[..., 1], a[..., 2] = 214, 160, 72
    a[..., 3] = 0.30 * 255 * edge_x * (0.35 + 0.65 * edge_y)
    im = Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA")
    d = ImageDraw.Draw(im)
    for y in (10, h - 11):
        d.rectangle((24, y - 3, w - 25, y + 3), fill=(176, 128, 58, 230))
        d.rectangle((24, y - 1, w - 25, y), fill=(236, 196, 120, 255))
    for x in (24, w - 25):
        d.ellipse((x - 9, h / 2 - 9, x + 9, h / 2 + 9), fill=(236, 196, 120, 255), outline=(120, 82, 34, 255), width=3)
    return im.filter(ImageFilter.GaussianBlur(0.6))


def bar_frame(btn):
    """A bar's frame: the button's bronze border with its face cut out."""
    out = btn.copy()
    w, h = CELL
    mask = Image.new("L", CELL, 255)
    ImageDraw.Draw(mask).rounded_rectangle((34, 30, w - 35, h - 31), radius=8, fill=0)
    alpha = Image.fromarray(np.minimum(np.asarray(out.getchannel("A")), np.asarray(mask.filter(ImageFilter.GaussianBlur(1.0)))))
    out.putalpha(alpha)
    return out


def plate(btn):
    """A plate for a name or a toast: the button a little darker."""
    out = ImageEnhance.Brightness(btn.convert("RGB")).enhance(0.8).convert("RGBA")
    out.putalpha(btn.getchannel("A"))
    return out


def section(btn):
    """A panel inside a window: the button's bronze edge around a see-through shade, so the
    window's leather shows through a little darker."""
    w, h = CELL
    shade = Image.new("RGBA", CELL, (0, 0, 0, 0))
    ImageDraw.Draw(shade).rounded_rectangle((30, 26, w - 31, h - 27), radius=10, fill=(12, 8, 4, 96))
    return Image.alpha_composite(shade, bar_frame(btn))


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    src, out = sys.argv[1], sys.argv[2]
    frame(f"{src}/frame.png").save(f"{out}/ui_leather.png", optimize=True)
    btn = button(f"{src}/button.png")
    parts = [btn, hover(btn), marker(), bar_frame(btn), plate(btn), section(btn)]
    sheet = Image.new("RGBA", (CELL[0], CELL[1] * len(parts)), (0, 0, 0, 0))
    for k, p in enumerate(parts):
        sheet.paste(p, (0, k * CELL[1]))
    sheet.save(f"{out}/ui_leather_parts.png", optimize=True)


if __name__ == "__main__":
    main()
