#!/usr/bin/env python3
"""Makes the interface's fonts from their sources (fontTools: `pip install fonttools`).

    scripts/fonts/build.py SOURCES

SOURCES holds the fonts as downloaded from their official places (raw files of the repositories):
  cinzel/Cinzel[wght].ttf, cinzel/OFL.txt                     (github.com/google/fonts, ofl/cinzel)
  alegreya/Alegreya[wght].ttf, alegreya/OFL.txt               (ofl/alegreya)
  alegreyasans/AlegreyaSans-Regular.ttf, -Medium.ttf, OFL.txt (ofl/alegreyasans)
  ebgaramond/EBGaramond[wght].ttf, ebgaramond/OFL.txt         (ofl/ebgaramond)
  notocjk/NotoSerifJP-Regular.otf, NotoSerifSC-Regular.otf, NotoSerifKR-Regular.otf,
          NotoSerifTC-Regular.otf, LICENSE
                                                              (github.com/notofonts/noto-cjk, Serif/SubsetOTF)

It writes
  crates/engine/fonts/   the fonts built into the game: the Latin fonts as static instances (no
                         variation tables, no hinting: the game rasterizes without either), cut to
                         the scripts the game's languages use; Noto Serif CJK JP and SC cut to the
                         characters of the engine's own language files (crates/engine/lang/ja.ron,
                         zh-hans.ron) with the kana and the CJK punctuation, so the runtime's texts
                         are drawn in every language without a project font;
  assets/starter_library/fonts/  Noto Serif CJK JP, SC, KR and TC for a game's own Japanese,
                         Chinese and Korean texts: cut to JIS X 0208 (levels 1 and 2), GB 2312,
                         KS X 1001 and Big5 level 1 (with Big5's symbols), each with the kana, the
                         punctuation and the full-width forms.
Each licence goes beside its font. Run it again after a language file of the engine gains
characters (the test `the_builtin_fonts_cover_the_runtime_texts` says so).
"""

import os
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
ENGINE = os.path.join(ROOT, "crates", "engine", "fonts")
STARTER = os.path.join(ROOT, "assets", "starter_library", "fonts")

# The Latin fonts keep these blocks: Basic Latin to Latin Extended-B, the combining marks, Greek,
# Cyrillic, Latin Extended Additional, punctuation, currency, letter-like symbols, number forms,
# arrows, mathematical operators, geometric shapes and the f-ligatures.
LATIN = "U+0020-007E,U+00A0-024F,U+0300-036F,U+0370-03FF,U+0400-052F,U+1E00-1EFF,U+2000-206F,U+20A0-20CF,U+2100-218F,U+2190-21FF,U+2200-22FF,U+25A0-25FF,U+FB00-FB06"
# Every CJK cut keeps these: CJK symbols and punctuation, hiragana, katakana, full-width forms,
# and the Latin-1 the fonts carry (a CJK line's digits and Latin letters).
CJK_ALWAYS = list(range(0x3000, 0x3100)) + list(range(0x31F0, 0x3200)) + list(range(0xFF00, 0xFFF0)) + list(range(0x20, 0x7F)) + list(range(0xA0, 0x100))


def cut(src, dst, unicodes, wght=None):
    """Writes `src` cut to `unicodes` (a list of code points or a range string) to `dst`."""
    font = TTFont(src)
    if wght is not None and "fvar" in font:
        font = instancer.instantiateVariableFont(font, {"wght": wght})
    opts = subset.Options()
    opts.layout_features = ["kern"]
    opts.hinting = False
    opts.name_IDs = ["*"]
    opts.name_languages = ["*"]
    opts.notdef_outline = True
    opts.drop_tables += ["DSIG", "STAT", "BASE", "VORG", "vhea", "vmtx"]
    s = subset.Subsetter(opts)
    if isinstance(unicodes, str):
        unicodes = subset.parse_unicodes(unicodes)
    s.populate(unicodes=unicodes)
    s.subset(font)
    # (The source's dates kept: the same sources make the same files, byte for byte.)
    font.recalcTimestamp = False
    font.save(dst)
    print(f"{os.path.relpath(dst, ROOT)}: {len(font.getBestCmap())} characters, {os.path.getsize(dst) // 1024} KiB")


def lang_chars(name):
    with open(os.path.join(ROOT, "crates", "engine", "lang", name), encoding="utf-8") as f:
        return {ord(c) for c in f.read()}


def codec_chars(codec, first, last):
    """The characters a double-byte code page has between lead bytes `first` and `last`."""
    out = set()
    for hi in range(first, last + 1):
        for lo in range(0x40, 0xFF):
            try:
                out.update(ord(c) for c in bytes([hi, lo]).decode(codec))
            except UnicodeDecodeError:
                pass
    return out


def licence(src, dst):
    with open(src, encoding="utf-8") as f, open(dst, "w", encoding="utf-8") as g:
        g.write(f.read())


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    src = sys.argv[1]
    os.makedirs(ENGINE, exist_ok=True)
    cut(os.path.join(src, "cinzel", "Cinzel[wght].ttf"), os.path.join(ENGINE, "Cinzel-SemiBold.ttf"), LATIN, wght=600)
    licence(os.path.join(src, "cinzel", "OFL.txt"), os.path.join(ENGINE, "Cinzel-OFL.txt"))
    cut(os.path.join(src, "alegreya", "Alegreya[wght].ttf"), os.path.join(ENGINE, "Alegreya-Regular.ttf"), LATIN, wght=400)
    licence(os.path.join(src, "alegreya", "OFL.txt"), os.path.join(ENGINE, "Alegreya-OFL.txt"))
    cut(os.path.join(src, "alegreyasans", "AlegreyaSans-Regular.ttf"), os.path.join(ENGINE, "AlegreyaSans-Regular.ttf"), LATIN)
    cut(os.path.join(src, "alegreyasans", "AlegreyaSans-Medium.ttf"), os.path.join(ENGINE, "AlegreyaSans-Medium.ttf"), LATIN)
    licence(os.path.join(src, "alegreyasans", "OFL.txt"), os.path.join(ENGINE, "AlegreyaSans-OFL.txt"))
    cut(os.path.join(src, "ebgaramond", "EBGaramond[wght].ttf"), os.path.join(ENGINE, "EBGaramond-Medium.ttf"), LATIN, wght=500)
    licence(os.path.join(src, "ebgaramond", "OFL.txt"), os.path.join(ENGINE, "EBGaramond-OFL.txt"))
    cjk = os.path.join(src, "notocjk")
    ja = sorted(lang_chars("ja.ron") | set(CJK_ALWAYS))
    sc = sorted(lang_chars("zh-hans.ron") | set(CJK_ALWAYS))
    cut(os.path.join(cjk, "NotoSerifJP-Regular.otf"), os.path.join(ENGINE, "NotoSerifCJKjp-Runtime.otf"), ja)
    cut(os.path.join(cjk, "NotoSerifSC-Regular.otf"), os.path.join(ENGINE, "NotoSerifCJKsc-Runtime.otf"), sc)
    licence(os.path.join(cjk, "LICENSE"), os.path.join(ENGINE, "NotoSerifCJK-OFL.txt"))
    # The starter library's: JIS X 0208 (Shift JIS lead bytes 0x81 to 0x9F, 0xE0 to 0xEA),
    # GB 2312 (EUC-CN lead bytes 0xA1 to 0xF7), KS X 1001 (EUC-KR lead bytes 0xA1 to 0xFE: the
    # 2,350 Hangul syllables, 4,888 Hanja and the symbols) and Big5 level 1 (lead bytes 0xA1 to
    # 0xC6: the symbols and the 5,401 common Hanzi).
    jis = codec_chars("shift_jis", 0x81, 0x9F) | codec_chars("shift_jis", 0xE0, 0xEA)
    gb = codec_chars("gb2312", 0xA1, 0xF7)
    ksx = codec_chars("euc_kr", 0xA1, 0xFE)
    big5 = codec_chars("big5", 0xA1, 0xC6)
    os.makedirs(STARTER, exist_ok=True)
    cut(os.path.join(cjk, "NotoSerifJP-Regular.otf"), os.path.join(STARTER, "noto_serif_cjk_jp.otf"), sorted(jis | set(CJK_ALWAYS) | lang_chars("ja.ron")))
    cut(os.path.join(cjk, "NotoSerifSC-Regular.otf"), os.path.join(STARTER, "noto_serif_cjk_sc.otf"), sorted(gb | set(CJK_ALWAYS) | lang_chars("zh-hans.ron")))
    cut(os.path.join(cjk, "NotoSerifKR-Regular.otf"), os.path.join(STARTER, "noto_serif_cjk_kr.otf"), sorted(ksx | set(CJK_ALWAYS)))
    cut(os.path.join(cjk, "NotoSerifTC-Regular.otf"), os.path.join(STARTER, "noto_serif_cjk_tc.otf"), sorted(big5 | set(CJK_ALWAYS)))
    licence(os.path.join(cjk, "LICENSE"), os.path.join(STARTER, "noto_serif_cjk_licence.txt"))


if __name__ == "__main__":
    main()
