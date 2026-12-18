"""The figures at the game's size, drawn by the engine (`model_sheet`): python3 gamesize.py [men|women] [outfit…]."""
import os
import subprocess
import sys

from PIL import Image, ImageDraw

import sheet as S
import study as ST

OUT = ST.OUT
SHEET = os.environ.get("MODEL_SHEET", "/home/shadowrom/Projects/rust2d/target/debug/examples/model_sheet")
STAND = dict(hero=1.7467, heroine=1.7069)          # (the kit's figures' `stand`, defs/models.ron)
ENV = dict(os.environ, HOME=f"{OUT}/game/home", RUSTPG_SETTINGS_DIR=f"{OUT}/game/home/s", RUSTPG_EDITOR_CONFIG=f"{OUT}/game/home/c",
           RUSTPG_LIBRARY=f"{OUT}/game/home/l", RUSTPG_MUTE="1")


def model_sheet(files, out, facing, anims="idle,walk,craft", moments=6):
    if os.path.exists(out) and os.path.getmtime(out) > max(os.path.getmtime(f) for f in files):
        return out
    args = [SHEET, out, files[0]] + [x for f in files[1:] for x in ("--part", f)] + ["--shared", f"{ST.LIB}/kit_clips.glb", "--anims", anims,
                                                                                    "--clip", "craft=Heavy_Hammer_Swing", "--facing", facing, "--moments", str(moments),
                                                                                    "--stand", str(STAND["heroine" if "heroine" in files[0] else "hero"])]
    r = subprocess.run(args, capture_output=True, text=True, env=ENV)
    if r.returncode != 0 or not os.path.exists(out):
        raise SystemExit(f"model_sheet failed: {r.stdout}\n{r.stderr}")
    return out


def rows_for(name, outfit, kind="medium"):
    rows = [("today" + (" (its shirt)" if outfit == "bare" else ""), ST.figure_files(name, ST.today(name, kind, "shirt" if outfit == "bare" else outfit)))]
    built = ST.build_light([ST.spec(name, kind, v, outfit) for v in "ABC"])
    import lowpoly as L
    for v in "ABC":
        rows.append((L.VARIANTS[v]["name"], ST.figure_files(name, built[ST.spec(name, kind, v, outfit)][0])))
    return rows


def sheet(name, outfit, kind="medium"):
    d = f"{OUT}/game/cells"
    os.makedirs(d, exist_ok=True)
    rows = rows_for(name, outfit, kind)
    ims = []
    for label, files in rows:
        tag = f"{name}_{kind}_{outfit}_{label.split(':')[0].split(' ')[0]}"
        a = Image.open(model_sheet(files, f"{d}/{tag}_down.png", "down"))
        b = Image.open(model_sheet(files, f"{d}/{tag}_left.png", "left"))
        im = Image.new("RGB", (a.width + b.width + 4, a.height), (40, 40, 40))
        im.paste(a, (0, 0))
        im.paste(b, (a.width + 4, 0))
        ims.append((label, im))
    lw = 110
    W, H = lw + ims[0][1].width, 34 + sum(im.height + 4 for _, im in ims)
    assert W <= 2048 and H <= 2048, (W, H)
    out = Image.new("RGB", (W, H), S.BG)
    dr = ImageDraw.Draw(out)
    sx = "women" if name == "heroine" else "men"
    dr.text((8, 8), f"At the game's size (the engine's model_sheet): {sx}, {kind}, {outfit}. Left: facing the camera; right: from the side", fill=(20, 20, 20), font=S.font(16))
    y = 34
    for label, im in ims:
        dr.text((6, y + 6), label, fill=(20, 20, 20), font=S.font(14))
        out.paste(im, (lw, y))
        y += im.height + 4
    p = f"{OUT}/sheets/1_game_{sx}_{outfit}{'' if kind == 'medium' else '_' + kind}.png"
    out.save(p)
    print("wrote", p, out.size)
    return p


if __name__ == "__main__":
    who = sys.argv[1:2] or ["men", "women"]
    outfits = sys.argv[2:] or ["shirt", "plate"]
    for w in (who if who[0] in ("men", "women") else ["men", "women"]):
        for o in outfits:
            sheet("hero" if w == "men" else "heroine", o)
