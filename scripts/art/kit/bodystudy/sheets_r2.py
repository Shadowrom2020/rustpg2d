"""Round 2 of the body study's sheets (r2_*): B of round 1 (its files kept in models/r1) beside B of round 2; the new hands.
python3 sheets_r2.py [NAME…]"""
import os
import sys

from PIL import Image, ImageDraw

import gamesize as G
import sheet as S
import sheets as SH
import study as ST

OUT = ST.OUT
R1 = f"{ST.MODELS}/r1"
SHEETS = SH.SHEETS


def r1(name, kind, outfit, hand=None, handle=False):
    return f"{R1}/lp_{name}_{kind}_B_{outfit}{'_' + hand if hand else ''}{'_h' if handle else ''}.glb"


def r2(name, kind, outfit, hand=None, handle=False, variant="B"):
    sp = ST.spec(name, kind, variant, outfit, hand, handle)
    return ST.build_light([sp])[sp][0]


def sx(name):
    return "women" if name == "heroine" else "men"


def compare_rows(name, outfit):
    ST.build_light([ST.spec(name, k, "B", outfit) for k in ("medium", "muscular")])
    return [("standard:\nround 1", ST.figure_files(name, r1(name, "medium", outfit))), ("standard:\nround 2", ST.figure_files(name, r2(name, "medium", outfit))),
            ("broad:\nround 1", ST.figure_files(name, r1(name, "muscular", outfit))), ("broad:\nround 2", ST.figure_files(name, r2(name, "muscular", outfit)))]


def poses(name, outfit):
    return SH.grid(compare_rows(name, outfit), SH.POSE5, f"{SHEETS}/r2_B_{sx(name)}_{outfit}.png",
                   title=f"Round 2: B of round 1 beside B of round 2, {sx(name)}, {outfit}, standard and broad")


def close(name, outfit="bare"):
    cols = [("rest", "rest, front", 0.0, 0, "upper"), ("rest", "rest, side", 0.0, 90, "upper"), ("raised", "raised, three-quarter", 0.0, 35, "upper"),
            ("raised", "raised, from behind", 0.0, 150, "upper"), ("side", "arms out, front", 0.0, 0, "upper"), ("reach", "reaching, side", 0.0, 80, "upper")]
    return SH.grid(compare_rows(name, outfit), cols, f"{SHEETS}/r2_close_{sx(name)}_{outfit}.png", title=f"Round 2, close: B round 1 and round 2, {sx(name)}, {outfit}",
                   size=(300, 340), cell=(240, 272))


def game(name, outfit):
    rows = [("today", ST.figure_files(name, ST.today(name, "medium", "shirt" if outfit == "bare" else outfit)))] + compare_rows(name, outfit)
    ims = []
    for label, files in rows:
        tag = f"r2_{name}_{outfit}_{label.replace(chr(10), '_').replace(':', '').replace(' ', '')}"
        a = Image.open(G.model_sheet(files, f"{OUT}/game/cells/{tag}_down.png", "down", moments=5))
        b = Image.open(G.model_sheet(files, f"{OUT}/game/cells/{tag}_left.png", "left", moments=5))
        im = Image.new("RGB", (a.width + b.width + 4, a.height), (40, 40, 40))
        im.paste(a, (0, 0))
        im.paste(b, (a.width + 4, 0))
        ims.append((label, im))
    return stack(ims, f"Round 2 at the game's size (model_sheet): {sx(name)}, {outfit}. Left: facing the camera; right: from the side",
                 f"{SHEETS}/r2_game_{sx(name)}_{outfit}.png")


def stack(ims, title, out, lw=110):
    W, H = lw + max(im.width for _, im in ims), 34 + sum(im.height + 4 for _, im in ims)
    assert W <= 2048 and H <= 2048, (W, H)
    o = Image.new("RGB", (W, H), S.BG)
    dr = ImageDraw.Draw(o)
    dr.text((8, 8), title, fill=(20, 20, 20), font=S.font(16))
    y = 34
    for label, im in ims:
        dr.text((6, y + 6), label, fill=(20, 20, 20), font=S.font(14))
        o.paste(im, (lw, y))
        y += im.height + 4
    o.save(out)
    print("wrote", out, o.size)
    return out


HCOLS = [("rest", "outside", 0.0, -90, "hand"), ("rest", "front (thumb side)", 0.0, -20, "hand"), ("rest", "inside", 0.0, 70, "hand"),
         ("rest", "from behind", 0.0, 180, "hand")]


def hands():
    rows = [("today\n(shirt)", ST.figure_files("hero", ST.today("hero", "medium", "shirt"))),
            ("round 1 (open)\nempty", ST.figure_files("hero", r1("hero", "medium", "bare", "open"))),
            ("round 1 (open)\na handle", ST.figure_files("hero", r1("hero", "medium", "bare", "open", True)))]
    for h in ("four", "block"):
        for hd in (False, True):
            rows.append((f"{'four fingers' if h == 'four' else 'index + block'}\n{'a handle' if hd else 'empty'}", ST.figure_files("hero", r2("hero", "medium", "bare", h, hd))))
    a = SH.grid(rows, HCOLS, f"{SHEETS}/r2_hands_bare.png", title="Round 2 hands: four fingers, and the index with the other three as one block",
                size=(260, 260), cell=(190, 190), label_w=125)
    rows = [("today\n(plate)", ST.figure_files("hero", ST.today("hero", "medium", "plate")))]
    for h in ("four", "block"):
        for hd in (False, True):
            rows.append((f"{'four fingers' if h == 'four' else 'index + block'}\n{'a handle' if hd else 'empty'}", ST.figure_files("hero", r2("hero", "medium", "plate", h, hd))))
    rows.append(("women, four\na handle", ST.figure_files("heroine", r2("heroine", "medium", "bare", "four", True))))
    rows.append(("women, block\na handle", ST.figure_files("heroine", r2("heroine", "medium", "bare", "block", True))))
    b = SH.grid(rows, HCOLS, f"{SHEETS}/r2_hands_plate_women.png", title="Round 2 hands: in gauntlets (plate), and the woman's",
                size=(260, 260), cell=(190, 190), label_w=125)
    # at the game's size: the craft (hammer) and idle, facing the camera
    ims = []
    for label, files in [("today", ST.figure_files("hero", ST.today("hero", "medium", "shirt"))), ("round 1 (open)", ST.figure_files("hero", r1("hero", "medium", "shirt"))),
                         ("four fingers", ST.figure_files("hero", r2("hero", "medium", "shirt", "four"))), ("index + block", ST.figure_files("hero", r2("hero", "medium", "shirt", "block")))]:
        p = G.model_sheet(files, f"{OUT}/game/cells/r2_hands_{label.split(' ')[0]}_{label.split(' ')[-1].strip('()')}.png", "down", anims="idle,craft", moments=6)
        im = Image.open(p)
        im = im.resize((im.width * 2, im.height * 2), Image.NEAREST).crop((0, 0, min(im.width * 2, 1900), im.height * 2))
        ims.append((label, im))
    c = stack(ims, "Round 2 hands at the game's size (model_sheet, shown at twice its pixels): idle and the hammer", f"{SHEETS}/r2_hands_game.png", lw=120)
    return a, b, c


def robe():
    rows = [("today", ST.figure_files("hero", ST.today("hero", "medium", "robe"))), ("round 2: B", ST.figure_files("hero", r2("hero", "medium", "robe"))),
            ("round 2: B,\nthe woman", ST.figure_files("heroine", r2("heroine", "medium", "robe")))]
    return SH.grid(rows, SH.POSE5, f"{SHEETS}/r2_robe.png", title="Round 2: the robe's skirt now follows the legs (the hammer's blow)")


FNS = dict(hands=hands, robe=robe,
           **{f"poses_{s}_{o}": (lambda n=n, o=o: poses(n, o)) for s, n in (("men", "hero"), ("women", "heroine")) for o in ("bare", "shirt")},
           **{f"close_{s}": (lambda n=n: close(n)) for s, n in (("men", "hero"), ("women", "heroine"))},
           **{f"game_{s}_{o}": (lambda n=n, o=o: game(n, o)) for s, n in (("men", "hero"), ("women", "heroine")) for o in ("bare", "shirt")})

if __name__ == "__main__":
    for n in sys.argv[1:] or list(FNS):
        FNS[n]()
