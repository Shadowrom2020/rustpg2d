"""Contact sheets for the body study: cells rendered by Blender (render_bl.py, through $BLENDER) and put together with labels by PIL."""
import json
import os
import subprocess
import tempfile
import time

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
BLENDER = os.environ.get("BLENDER", "/home/shadowrom/Projects/rust2d/target/meshy-heads-pilot/work/tools/bin/blender")
BG = (154, 165, 150)


def font(size):
    for f in ("/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
              "/usr/share/fonts/noto/NotoSans-Regular.ttf"):
        if os.path.exists(f):
            return ImageFont.truetype(f, size)
    return ImageFont.load_default()


def render(cells, tmp):
    """cells: dicts with out, yaw, pitch, center, height, size and meshes [(P, T, C)]. Renders the ones whose file is missing."""
    todo = [c for c in cells if not os.path.exists(c["out"])]
    if not todo:
        return
    arrays, spec = {}, []
    for k, c in enumerate(todo):
        for m, (P, T, C, *N) in enumerate(c["meshes"]):
            if N and N[0] is not None:
                arrays[f"c{k}_{m}_N"] = np.asarray(N[0], np.float32)
            arrays[f"c{k}_{m}_P"] = np.asarray(P, np.float32)
            arrays[f"c{k}_{m}_T"] = np.asarray(T, np.int32)
            arrays[f"c{k}_{m}_C"] = np.asarray(C, np.float32)
        spec.append({k2: v for k2, v in c.items() if k2 != "meshes"})
    os.makedirs(tmp, exist_ok=True)
    fd, path = tempfile.mkstemp(suffix=".npz", dir=tmp)
    os.close(fd)
    np.savez(path, spec=json.dumps(spec), **arrays)
    t = time.time()
    r = subprocess.run([BLENDER, "-b", "--factory-startup", "-P", f"{HERE}/render_bl.py", "--", path], capture_output=True, text=True)
    os.remove(path)
    if r.returncode != 0 or any(not os.path.exists(c["out"]) for c in todo):
        raise SystemExit(f"render failed:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
    print(f"  rendered {len(todo)} cells in {time.time() - t:.0f} s", flush=True)


def compose(grid, out, title=None, col_labels=None, row_labels=None, cell=None, label_w=150, bg=BG):
    """grid: rows of cell image paths (None = empty). Writes a labelled sheet; asserts it stays under 2048 px a side."""
    ims = [[Image.open(p).convert("RGBA") if p else None for p in row] for row in grid]
    cw, ch = cell or next(im.size for row in ims for im in row if im)
    top = (40 if title else 0) + (28 if col_labels else 0)
    lw = label_w if row_labels else 0
    W, H = lw + cw * max(len(r) for r in grid), top + ch * len(grid)
    assert W <= 2048 and H <= 2048, f"{out}: {W} x {H}"
    sheet = Image.new("RGB", (W, H), bg)
    d = ImageDraw.Draw(sheet)
    if title:
        d.text((8, 8), title, fill=(20, 20, 20), font=font(20))
    if col_labels:
        for i, t in enumerate(col_labels):
            d.text((lw + i * cw + 6, top - 24), t, fill=(20, 20, 20), font=font(15))
    for r, row in enumerate(ims):
        if row_labels:
            yy = top + r * ch + 6
            for line in row_labels[r].split("\n"):
                d.text((6, yy), line, fill=(20, 20, 20), font=font(15))
                yy += 19
        for c, im in enumerate(row):
            if im is None:
                continue
            if im.size != (cw, ch):
                im = im.resize((cw, ch), Image.LANCZOS)
            sheet.paste(im, (lw + c * cw, top + r * ch), im)
            d.rectangle([lw + c * cw, top + r * ch, lw + (c + 1) * cw - 1, top + (r + 1) * ch - 1], outline=(120, 130, 118))
    sheet.save(out)
    print("wrote", out, sheet.size, flush=True)
    return out
