#!/usr/bin/env python3
"""The spell icons and spell effects of the spells added in 0.46: a glyph of 11 x 11 cells for each.

    python3 scripts/art/spells/make.py OUT [ID ...]

writes OUT/icons/spells/ID.png (32 x 32: the school's badge, the glyph outlined, a dot a spell level) and
OUT/textures/fx/fx_ID.png (ten frames of 64 x 64: the glyph appears, does what its motion says, goes), and
OUT/icons/items/ID.png for the things a spell leaves in the bag. The files go
into a project with the editor's tools (`write_asset`), never over a file of the example, which may be a link.
"""
import math
import os
import random
import sys

from PIL import Image

SCHOOLS = {
    "abjuration": ((81, 148, 255), (190, 220, 255)),
    "conjuration": ((54, 189, 175), (170, 245, 230)),
    "divination": ((121, 202, 229), (200, 240, 250)),
    "enchantment": ((255, 108, 202), (255, 190, 230)),
    "evocation": ((255, 121, 67), (255, 210, 150)),
    "illusion": ((175, 135, 255), (230, 210, 255)),
    "necromancy": ((128, 101, 165), (205, 190, 225)),
    "transmutation": ((202, 189, 81), (235, 230, 150)),
}
DARK = (20, 16, 24)
# '#' white, 'o' the school's light, others by name.
INK = {"#": (255, 253, 245), "g": (120, 205, 95), "G": (60, 140, 70), "r": (240, 95, 70), "y": (255, 215, 90), "b": (95, 165, 255), "B": (55, 100, 200), "n": (170, 120, 75), "k": (95, 90, 110), "p": (190, 120, 235)}

# id: (school, level, motion, glyph). Motions: rise, spin (a ring turns), burst, fall, wave, beat.
GLYPHS = {
    "druidcraft": ("transmutation", 0, "rise", "....rrr....|...ryyyr...|...ryyyr...|....rrr....|.....G.....|..gg.G.....|.gggG.gg...|..gggG.ggg.|.....GGgg..|.....G.....|.....G....."),
    "elementalism": ("transmutation", 0, "spin", "....r.r....|...rryr....|...ryyr....|....rr.....|bb......nn.|bbbb..nnnn.|.bb....nnnn|...........|..ooo.oo...|.o...o..oo.|..oo...o..."),
    "mage-hand": ("conjuration", 0, "rise", "....#.#....|..#.#.#.#..|..#.#.#.#..|..#.#.#.#..|..#######..|#.#######..|#########..|.########..|..#######..|...#####...|...ooooo..."),
    "mending": ("transmutation", 0, "beat", "ooo........|o.oo.......|o..oo......|ooooo#.#...|..ooo.#.#..|.....#.#...|..#.#ooo...|...#.ooooo.|......oo..o|.......oo.o|........ooo"),
    "minor-illusion": ("illusion", 0, "wave", ".ooooooooo.|o..oo.oo..o|o.o..o..o.o|.ooooooooo.|...........|...#####...|..#.###.#..|..#######..|..#.....#..|..##...##..|...#####..."),
    "prestidigitation": ("transmutation", 0, "burst", "y....#....y|...........|......#..y.|.......n...|..y...n....|.....n.....|....n...#..|...n.......|..n....y...|.n........#|n....y....."),
    "thaumaturgy": ("transmutation", 0, "wave", "......##..#|....####.#.|..######..#|########.#.|########..#|########.#.|..######..#|....####.#.|......##..#|.oo........|.oo........"),
    "create-or-destroy-water": ("transmutation", 1, "fall", ".....b.....|....bbb....|....bbb....|...bbbbb...|..bb#bbbb..|..b#bbbbb..|.bb#bbbbbb.|.bb##bbbbb.|.bbbbbbbbb.|..bbbbbbb..|....bbb...."),
    "disguise-self": ("illusion", 1, "wave", "#.........#|##..###..##|###########|#k.###k.###|#..k#...k##|#.kk#.kk.##|###########|.####k####.|.###...###.|..#######..|....###...."),
    "floating-disk": ("conjuration", 1, "rise", "...nnnnn...|...nyynn...|...nnnnn...|..#######..|###########|###########|..ooooooo..|...........|...o.o.o...|....o.o....|.....o....."),
    "silent-image": ("illusion", 1, "rise", "#.#.#.#.#.#|...........|#....G....#|....GGG....|#..GGgGG..#|...GggGG...|#.GGGgGGG.#|.....n.....|#....n....#|...........|#.#.#.#.#.#"),
    "speak-with-animals": ("divination", 1, "beat", "..nn...nn..|..nnn.nnn..|..nnn.nnn..|...nn.nn...|n....n....n|nn.nnnnn.nn|nn.nnnnn.nn|..nnnnnnn..|..nnnnnnn..|..nnn.nnn..|...n...n..."),
    "unseen-servant": ("conjuration", 1, "wave", "....o.o....|...o...o...|....o.o....|..o.....o..|.o.......o.|.o..###..o.|...#...#...|.#########.|...#####...|....#.#....|...##.##..."),
    "alter-self": ("transmutation", 2, "beat", "..##...ggg.|.####.ggggg|.#k##.ggkgg|.####.ggggg|..##...ggg.|...........|.####.ggggg|######ggggg|######g.ggg|.#..#.g...g|.#..#.g...g"),
    "arcane-lock": ("abjuration", 2, "spin", "...#####...|..#.....#..|..#.....#..|..#.....#..|.yyyyyyyyy.|.yyyykyyyy.|.yyykkkyyy.|.yyyykyyyy.|.yyyykyyyy.|.yyyyyyyyy.|..o.o.o.o.."),
    "augury": ("divination", 2, "fall", ".##.....n..|####...n...|##k#..n....|.##..n.....|...n#......|..n.##.....|.n...###...|n.....####.|...n..###k#|..n....####|.n......##."),
    "detect-thoughts": ("divination", 2, "beat", "...oooo....|.oooooooo..|oo.oo.ooooo|ooo..oo..oo|oooooooooo.|.ooo.oooo..|...ooo.....|.....oo....|......oo...|....#......|..#........"),
    "enthrall": ("enchantment", 2, "wave", "...ooooo...|..o.....o..|.o..ooo..o.|.o.o...o.o.|.o.o.#.o.o.|.o.o.##..o.|.o..o....o.|..o..ooooo.|...o......o|....oooooo.|..........."),
    "locate-animals-or-plants": ("divination", 2, "spin", "...###.....|..#.g.#....|.#.ggg.#...|#.ggGgg.#..|#..gGg..#..|.#..G..#...|..#...#....|...###.#...|.......nn..|........nn.|.........nn"),
    "locate-object": ("divination", 2, "spin", "...ooooo...|..o..r..o..|.o..rr...o.|o...rr....o|o..rrr....o|o...###...o|o...##....o|.o..##...o.|..o..#..o..|...ooooo...|..........."),
    "phantasmal-force": ("illusion", 2, "beat", ".pp.....pp.|.ppp...ppp.|..ppppppp..|.ppppppppp.|.pr.ppp.rp.|.prrpppprp.|.ppppppppp.|.p#p#p#p#p.|..#.#.#.#..|..ppppppp..|...ppppp..."),
    "rope-trick": ("transmutation", 2, "rise", "..ooooooo..|.o..kkk..o.|..ooooooo..|.....n.....|....n......|.....n.....|......n....|.....n.....|....n......|..nnnnn....|..n.n.n...."),
    "zone-of-truth": ("enchantment", 2, "beat", ".....y.....|.yyyyyyyyy.|.y...y...y.|y.y..y..y.y|#.#..y..#.#|###..y..###|.....y.....|.....y.....|...yyyyy...|o.........o|.ooooooooo."),
    "blink": ("transmutation", 3, "wave", "..##.......|.####.....o|..##.....o.|.####.....o|######..o..|.####....o.|.####.....o|.#..#...o..|.#..#....o.|.#..#.....o|##.##...o.."),
    "clairvoyance": ("divination", 3, "beat", "....ooo....|...o...o...|...o.#.o...|...o...o...|....ooo....|.....o.....|.kkkkkkkkk.|.k.......k.|.k..y....k.|.k.......k.|.kkkkkkkkk."),
    "gaseous-form": ("transmutation", 3, "wave", "....##.....|...####....|...#k#k....|...####....|..######...|.########..|..#######..|o..#####..o|.oo..##.oo.|..ooo.ooo..|....ooo...."),
    "major-image": ("illusion", 3, "rise", "#.#.#.#.#.#|......g....|#...ggg.g.#|...ggkgggg.|#..gggggg.#|.....ggg...|#.g.gggg..#|..ggggggg..|#..gg.gg..#|..gg..gg...|#.#.#.#.#.#"),
    "plant-growth": ("transmutation", 3, "rise", "..g.....g..|.ggg...ggg.|..G.g.g.G..|..GgggggG..|...GgggG...|.g..GgG..g.|ggg..G..ggg|.G.g.G.g.G.|..GggGggG..|...GGGGG...|....nGn...."),
    "sending": ("divination", 3, "burst", ".########..|#........#.|#.#.##.#.#.|#........#.|#.##.#.#.#.|#........#.|.########..|...#.......|..#....o.o.|.#....o.o..|.....o.o..."),
    "speak-with-dead": ("necromancy", 3, "beat", "..#######..|.#########.|.##.###..#.|.#...#...#.|.##.###.##.|.####.####.|..#######..|..#.#.#.#..|...........|..#.#.#.#..|..#######.."),
    "speak-with-plants": ("transmutation", 3, "beat", ".....gg....|..gg.gGg...|.gGgggg....|..gg.G.....|.....G.gg..|.....GGgGg.|..#..G.gg..|.#...G...#.|#.#..G..#.#|.#..nnn..#.|....nnn...."),
    "tiny-hut": ("evocation", 3, "rise", "....ooo....|..oo...oo..|.o.......o.|o....#....o|o...###...o|o..#####..o|o.###k###.o|o.###k###.o|ooooooooooo|...........|..G..G..G.."),
    "arcane-eye": ("divination", 4, "wave", "...........|...#####...|..#######..|.###pkp###.|###pkkkp###|.###pkp###.|..#######..|...#####...|.o...o...o.|..o.o.o.o..|...o...o..."),
    "divination": ("divination", 4, "beat", ".....y.....|...y.y.y...|....yyy....|.yyyy#yyyy.|....yyy....|...y.y.y...|.....y.....|..ooooooo..|.o...#...o.|.o..#.#..o.|..ooooooo.."),
    "fabricate": ("transmutation", 4, "burst", "..kkkkkk...|.kkkkkkkk..|..kkkkkk...|....nn.....|....nn..y..|....nn...y.|....nn.y...|....nn.....|..ooooooo..|.ooooooooo.|...ooooo..."),
    "locate-creature": ("divination", 4, "spin", ".....r.....|.....r.....|...#####...|..#..n..#..|.#..nnn..#.|rr..nnn..rr|.#.nnnnn.#.|..#nnnnn#..|...#####...|.....r.....|.....r....."),
    "resilient-sphere": ("abjuration", 4, "spin", "...ooooo...|..o#....o..|.o#..#...o.|o#..###...o|o....#....o|o...###...o|o..#.#.#..o|o....#....o|.o..#.#..o.|..o.#.#.o..|...ooooo..."),
    "commune": ("divination", 5, "fall", "..y..y..y..|...y.y.y...|....yyy....|.yyyyyyyyy.|....yyy....|...........|...#...#...|...##.##...|...##.##...|..###.###..|..###.###.."),
    "commune-with-nature": ("divination", 5, "rise", "....ggg....|..ggggggg..|.gggGgGggg.|.ggGgGgGgg.|..gggGggg..|.....n.....|.....n.....|....nnn....|..nn.n.nn..|.n..n.n..n.|b..b.b.b..b"),
    "contact-other-plane": ("divination", 5, "spin", "o....p....o|.o.ppppp.o.|..pp###pp..|.pp##k##pp.|pp##kkk##pp|p.#kkkkk#.p|pp##kkk##pp|.pp##k##pp.|..pp###pp..|.o.ppppp.o.|o....p....o"),
    "geas": ("enchantment", 5, "beat", ".kk.....kk.|k..k...k..k|k..kkkkk..k|k..k...k..k|.kk.....kk.|...........|..#######..|.#ooooooo#.|.#o##o##o#.|.#ooooooo#.|..#######.."),
    "mislead": ("illusion", 5, "wave", "..##....oo.|.####..o..o|..##....oo.|.####..o..o|######o....|.####..o..o|.####..o..o|.#..#..o..o|.#..#..o..o|.#..#..o..o|##.##.oo.oo"),
    "modify-memory": ("enchantment", 5, "wave", "########...|#......##..|#.ooo..###.|#........#.|#.oooo.o.#.|#..y.....#.|#.y.y....#.|#..y..rr.#.|#....rr..#.|#...rr...#.|####..####."),
    "scrying": ("divination", 5, "beat", "...ooooo...|..o.....o..|.o..###..o.|.o.#.k.#.o.|.o.#kkk#.o.|.o.#.k.#.o.|.o..###..o.|..o.....o..|...ooooo...|..nnnnnnn..|.nnnnnnnnn."),
    "seeming": ("illusion", 5, "wave", ".#.#.......|.###.......|.k#k..o.o..|.###..ooo..|..#...kok..|......ooo..|.y.y...o...|.yyy.......|.kyk..p.p..|.yyy..ppp..|..y...kpk.."),
    "wind-walk": ("transmutation", 6, "wave", "......###..|.....#...#.|.........#.|#########..|...........|########...|........#..|####....#..|....#.##...|....#......|..##......."),
    "etherealness": ("conjuration", 7, "wave", "....ooo....|..oo...oo..|.o..#.#..o.|.o.#####.o.|o..#k#k#..o|o..#####..o|o..#####..o|.o.#####.o.|.o.#.#.#.o.|..oo...oo..|....ooo...."),
    "magnificent-mansion": ("conjuration", 7, "rise", "..#..#..#..|..y..y..y..|.ooooooooo.|ooooooooooo|.#########.|.#y#y#y#y#.|.#########.|.#y##n##y#.|.###nnn###.|.###nny###.|ooooooooooo"),
    "control-weather": ("transmutation", 8, "fall", "y..y..y....|.y.yy.y....|..yyyy.....|yyyyy.###..|..yy######.|...########|..#########|...........|..b..#..b..|.b..#.#.b..|b....#.b..."),
    "glibness": ("enchantment", 8, "burst", "..rr...rr..|.rrrr.rrrr.|rrrrrrrrrrr|rkkkkkkkkkr|.r###.###r.|..rkkkkkr..|..rryyyrr..|...ryyyr...|....yyy....|....yyy....|.....y....."),
    "maze": ("conjuration", 8, "spin", "###########|#.....#...#|#.###.#.#.#|#.#.....#.#|#.#.#####.#|#.#.#r..#.#|#.#.###.#.#|#.#.....#.#|#.#######.#|#.........#|#####.#####"),
    "shapechange": ("transmutation", 9, "beat", "..r.....r..|..rr...rr..|...rrrrr...|..rryryrr..|r.rrrrrrr.r|rr.rrrrr.rr|rrr.r#r.rrr|rrrrr#rrrrr|.rrr.r.rrr.|..r..r..r..|....rrr...."),
    "true-polymorph": ("transmutation", 9, "spin", "..###......|.#k#k#...o.|.#####..ooo|..###.....o|..........o|o.......oo.|o....ggg...|o...ggggg..|ooo.gkgkg..|.o..ggggg..|....g.g.g.."),
    "wish": ("conjuration", 9, "burst", ".....y.....|.....y.....|....yyy....|....y#y....|yyyyy#yyyyy|.yy#####yy.|..yyy#yyy..|...yy#yy...|..yyy.yyy..|..yy...yy..|.yy.....yy."),
    "message": ("transmutation", 0, "wave", "...........|.#######...|#.......#..|#.k.k.k.#..|#.......#..|.###.###...|...##....o.|...#...o..o|........o.o|.......o..o|.........o."),
    "animal-messenger": ("enchantment", 2, "rise", "......##...|.....#k##..|.....####y.|....####...|.#######...|nnn#####...|.nnn###....|..nnn##....|....#.#....|....y.y....|..........."),
    "hallucinatory-terrain": ("illusion", 4, "wave", "#.#.#.#.#.#|...........|#....#....#|....#k#....|#..#kkk#..#|..#kkkkk#..|#gG#kkk#gG#|.ggGGkGGgg.|#ggGGgGGgg#|..n..n..n..|#.#.#.#.#.#"),
    "creation": ("illusion", 5, "burst", "y....o....y|....ooo....|..ooooooo..|o#########o|.#kkkkkkk#.|.#knnnnnk#.|.#knnnnnk#.|.#knnnnnk#.|.#kkkkkkk#.|.#########.|y.........y"),
    "dream": ("illusion", 5, "beat", "...###...y.|..###...yyy|.###.....y.|.##........|###...y....|###........|###........|.###.....#.|.####...##.|..#######..|....####..."),
    "legend-lore": ("divination", 5, "fall", ".....y.....|..y.....y..|...........|.###...###.|####.#.####|#kk##n##kk#|####.n.####|#kk##n##kk#|####.n.####|#kk##n##kk#|nnnnnnnnnnn"),
    "reincarnate": ("necromancy", 5, "spin", "....ooo....|..o.....o..|.o...gg..o.|.o..gggg.o.|o..gGgg...o|o..ggG....o|o...G.....o|.o..G....o.|.o.nnn...o.|..o.....o..|....ooo...."),
    "project-image": ("illusion", 7, "wave", ".##.....oo.|####...o..o|.##.....oo.|.##.....oo.|####...o..o|####...o..o|####...o..o|.##.....oo.|.##.....oo.|.##.....oo.|###....o.o."),
    "phantom-steed": ("illusion", 3, "wave", "....#.#....|...#####...|..##k####..|.#########.|#######.##.|###.####.#o|....#####.o|...######o.|..#######..|.#########.|.ooooooooo."),
    "meld-into-stone": ("transmutation", 3, "fall", "...kkkkk...|..kkkkkkk..|.kkk###kkk.|.kkk###kkk.|kkkkk#kkkkk|kkk#####kkk|kk#k###k#kk|kkkk###kkkk|kkkk#k#kkkk|kkkk#k#kkkk|kkkkkkkkkkk"),
    "imprisonment": ("abjuration", 9, "spin", "###########|.#..#.#..#.|.#..#.#..#.|.#.rrrrr.#.|.#.r#r#r.#.|.#.rrrrr.#.|.#..#.#..#.|.#..#y#..#.|.#..#.#..#.|.#..#.#..#.|###########"),
    "gentle-repose": ("necromancy", 2, "rise", "....oo.....|...oo......|...oo...y..|...ooo.o...|....ooo....|...........|.##........|####nnnnnn.|#########n#|###########|.k.......k."),
    "secret-chest": ("conjuration", 4, "rise", "...o...o...|..nnnnnnn..|.nnnnnnnnn.|.nnnnnnnnn.|.yyyyyyyyy.|.nnnkyknnn.|.nnnnynnnn.|.nnnnnnnnn.|.yyyyyyyyy.|...........|.o.o.o.o.o."),
    "demiplane": ("conjuration", 8, "wave", "..ooooooo..|.oBBBBBBBo.|.oBB#BBBBo.|.oBBBBBBBo.|.oBBBBB#Bo.|.oB#BBBBBo.|.oBBBBBByo.|.oBBBBBBBo.|.oBBB#BBBo.|.oBBBBBBBo.|ooooooooooo"),
    "instant-summons": ("conjuration", 6, "burst", "....bbb....|..bbbbbbb..|.bb#bbbbbb.|.b#bbbbbBb.|..bbbbbBb..|...bbbBb...|....bBb....|.....b.....|...........|#..#.#.#..#|.##.###.##."),
}

# The things a spell leaves in the caster's bag: OUT/icons/items/ID.png, the glyph alone.
THINGS = {
    "chest-replica": "...........|..nnnnnnn..|.nnnnnnnnn.|.nnnnnnnnn.|.yyyyyyyyy.|.nnnkyknnn.|.nnnnynnnn.|.nnnnnnnnn.|.yyyyyyyyy.|.k.......k.|...........",
    "summoning-sapphire": "...........|...bbbbb...|..bb##bbbb.|.bb#bbbbBbb|.bbbbbbbBBb|..bbbbbBBb.|...bbbBBb..|....bbBb...|.....bb....|...........|...........",
}


def cells(glyph):
    rows = glyph.split("|")
    assert len(rows) == 11 and all(len(r) == 11 for r in rows), glyph
    return [(x, y, c) for y, r in enumerate(rows) for x, c in enumerate(r) if c != "."]


def colour(c, school):
    return SCHOOLS[school][1] if c == "o" else INK.get(c, INK["#"])


def draw_glyph(im, glyph, school, ox, oy):
    """Two pixels a cell, a dark line around."""
    put = im.putpixel
    solid = {(ox + x * 2 + i, oy + y * 2 + j): c for x, y, c in cells(glyph) for i in (0, 1) for j in (0, 1)}
    for (x, y) in solid:
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                if (x + i, y + j) not in solid:
                    put((x + i, y + j), DARK + (255,))
    for (x, y), c in solid.items():
        k = colour(c, school)
        put((x, y), k + (255,))


def thing(glyph):
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    draw_glyph(im, glyph, "conjuration", 5, 5)
    return im


def icon(school, level, glyph):
    main = SCHOOLS[school][0]
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    put = im.putpixel
    for y in range(32):
        for x in range(32):
            edge = x in (0, 31) or y in (0, 31)
            if (x in (0, 1, 30, 31) and y in (0, 31)) or (x in (0, 31) and y in (0, 1, 30, 31)):
                continue
            f = 0.72 - 0.36 * y / 31
            c = tuple(int(v * f) for v in main)
            if edge:
                c = tuple(int(v * 0.33) for v in main)
            elif x == 1 or y == 1:
                c = main
            put((x, y), c + (255,))
    draw_glyph(im, glyph, school, 5, 6)
    for n in range(level):
        x, y = 28 - 3 * (n % 9), 3
        put((x, y), (255, 240, 180, 255))
        put((x, y + 1), (200, 170, 90, 255))
    return im


def effect(name, school, motion, glyph):
    rnd = random.Random(name)
    main, light = SCHOOLS[school]
    im = Image.new("RGBA", (640, 64), (0, 0, 0, 0))
    sparks = [(rnd.uniform(0, math.tau), rnd.uniform(6, 26), rnd.random()) for _ in range(rnd.randint(14, 26))]
    ring = rnd.randint(20, 27)
    body = {(x, y): c for x, y, c in cells(glyph)}
    for f in range(10):
        t = f / 9
        a = min(1.0, (f + 1) / 3, (10 - f) / 3)
        px = {}

        def dot(x, y, c, alpha):
            x, y = int(round(x)), int(round(y))
            if 0 <= x < 64 and 0 <= y < 64 and alpha > 0.03:
                px[(x, y)] = c + (int(255 * min(1, alpha)),)

        # What goes on around the glyph.
        if motion == "spin":
            for k in range(72):
                g = k / 72 * math.tau
                on = (k + f * 4) % 18 < 11
                dot(32 + math.cos(g) * ring, 32 + math.sin(g) * ring, light if on else main, a * (0.95 if on else 0.35))
        for g, r, w in sparks:
            if motion == "burst":
                d, hx, hy = r * (0.3 + 0.9 * t), 0, 0
            elif motion == "rise":
                d, hx, hy = r * 0.8, 0, 10 - 24 * t
            elif motion == "fall":
                d, hx, hy = r * 0.8, 0, -14 + 26 * t
            elif motion == "wave":
                d, hx, hy = r * 0.9, 5 * math.sin(t * math.tau + g), -4 * t
            elif motion == "beat":
                d, hx, hy = r * (0.75 + 0.25 * math.sin(t * math.tau * 2)), 0, 0
            else:
                d, hx, hy = r * 0.7, 0, 0
            g2 = g + (t * 1.6 if motion == "spin" else 0)
            dot(32 + math.cos(g2) * d + hx, 32 + math.sin(g2) * d + hy, light if w > 0.5 else main, a * (1 if (f + int(w * 10)) % 4 else 0.3))
        # The glyph: two pixels a cell, dark around.
        lift = {"rise": 4 - 8 * t, "fall": -6 + 8 * t, "beat": 0}.get(motion, 0)
        scale = 2.0 + (0.18 * math.sin(t * math.tau * 2) if motion == "beat" else 0) + (0.5 * t if motion == "burst" else 0)
        half = 5.5 * scale
        spots = {}
        for y in range(-2, int(2 * half) + 3):
            shift = math.sin(t * math.tau + y / 3.5) * 2 if motion == "wave" else 0
            for x in range(-5, int(2 * half) + 6):
                c = body.get((math.floor(x / scale), math.floor(y / scale)))
                if c:
                    spots[(round(32 - half + x + shift), round(32 - half + y + lift))] = c
        for (x, y) in spots:
            for i, j in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                if (x + i, y + j) not in spots:
                    dot(x + i, y + j, tuple(v // 3 for v in main), a * 0.8)
        for (x, y), c in spots.items():
            dot(x, y, colour(c, school), a)
        for (x, y), c in px.items():
            im.putpixel((f * 64 + x, y), c)
    return im


def main():
    out, want = sys.argv[1], sys.argv[2:]
    for d in ("icons/spells", "icons/items", "textures/fx"):
        os.makedirs(os.path.join(out, d), exist_ok=True)
    for name, (school, level, motion, glyph) in GLYPHS.items():
        if want and name not in want:
            continue
        icon(school, level, glyph).save(os.path.join(out, "icons/spells", name + ".png"))
        effect(name, school, motion, glyph).save(os.path.join(out, "textures/fx", "fx_" + name + ".png"))
    for name, glyph in THINGS.items():
        if not want or name in want:
            thing(glyph).save(os.path.join(out, "icons/items", name + ".png"))


if __name__ == "__main__":
    main()
