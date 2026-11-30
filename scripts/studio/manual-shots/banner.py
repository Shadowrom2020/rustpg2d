"""The README's banner (Documentation/images/banner.webp): a 1280 x 400 crop of a game picture with the
   title panel over it, drawn with the starter library's monogram font.
   banner.py SHOT.png X Y OUT.png   (X, Y = the crop's top left corner in SHOT; game/banner.txt takes
   the shot, cropped at 0, 20; then convert OUT.png to lossless WebP as run.sh says)"""
import sys
from PIL import Image, ImageDraw, ImageFont
shot, x, y, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
FONT = sys.argv[5] if len(sys.argv) > 5 else 'assets/starter_library/fonts/monogram.ttf'
bg = Image.open(shot).convert('RGB').convert('RGBA').crop((x, y, x + 1280, y + 400))

def text_img(s, scale, col, keep_line=False):
    f = ImageFont.truetype(FONT, 16)
    l, t, r, b = f.getbbox(s)
    im = Image.new('RGBA', (r + 2, 20), (0, 0, 0, 0))
    ImageDraw.Draw(im).text((0, 0), s, font=f, fill=col)
    # pixel font: hard edges, then scaled up by whole pixels
    a = im.getchannel('A').point(lambda v: 255 if v >= 128 else 0)
    im.putalpha(a)
    l, t, r, b = im.getbbox()
    im = im.crop((l, 4, r, 16) if keep_line else (l, t, r, b))
    return im.resize((im.width * scale, im.height * scale), Image.NEAREST)

panel = Image.new('RGBA', bg.size, (0, 0, 0, 0))
d = ImageDraw.Draw(panel)
box = (428, 97, 849, 262)
d.rectangle(box, fill=(18, 18, 28, 200))
d.rectangle(box, outline=(201, 160, 60, 255), width=2)
out_im = Image.alpha_composite(bg, panel)
cx = (box[0] + box[2] + 1) // 2
for s, scale, col, top in [("R(ust)PG2D", 6, (242, 200, 75, 255), 114), ("2D RPG engine & editor", 2, (240, 240, 235, 255), 194),
                           ]:
    t = text_img(s, scale, col)
    out_im.alpha_composite(t, (cx - t.width // 2, top))
# the small line: words with a dot between them, 318 px wide as before
words = [text_img(w, 1, (200, 200, 205, 255), True) for w in "free|open source|Windows|macOS|Linux|Web".split("|")]
gap = (318 - sum(w.width for w in words)) / (len(words) - 1)
xx = cx - 159
for k, w in enumerate(words):
    out_im.alpha_composite(w, (round(xx), 234))
    xx += w.width
    if k < len(words) - 1:
        ImageDraw.Draw(out_im).rectangle((round(xx + gap / 2 - 1), 239, round(xx + gap / 2) + 1, 241), fill=(200, 200, 205, 255))
        xx += gap
out_im.convert('RGB').save(out)
