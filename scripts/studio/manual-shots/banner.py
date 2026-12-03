"""The README's banner (Documentation/images/banner.webp): a 1280 x 400 crop of a game picture with the
   title panel over it, drawn with the game's own fonts (Cinzel for the title, Alegreya Sans for the
   lines: crates/engine/fonts, as the title screen and the HUD use them).
   banner.py SHOT.png X Y OUT.png   (X, Y = the crop's top left corner in SHOT; game/banner.txt takes
   the shot, cropped at 0, 40; then convert OUT.png to lossless WebP as run.sh says)"""
import sys
from PIL import Image, ImageDraw, ImageFont
shot, x, y, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
FONTS = 'crates/engine/fonts/'
TITLE = ImageFont.truetype(FONTS + 'Cinzel-SemiBold.ttf', 60)
LINE = ImageFont.truetype(FONTS + 'AlegreyaSans-Medium.ttf', 30)
SMALL = ImageFont.truetype(FONTS + 'AlegreyaSans-Regular.ttf', 19)
bg = Image.open(shot).convert('RGB').convert('RGBA').crop((x, y, x + 1280, y + 400))

panel = Image.new('RGBA', bg.size, (0, 0, 0, 0))
d = ImageDraw.Draw(panel)
box = (410, 52, 870, 228)
d.rounded_rectangle(box, radius=6, fill=(24, 17, 12, 214))
d.rounded_rectangle(box, radius=6, outline=(196, 158, 88, 255), width=2)
d.rounded_rectangle((box[0] + 6, box[1] + 6, box[2] - 6, box[3] - 6), radius=4, outline=(120, 92, 52, 200), width=1)
out_im = Image.alpha_composite(bg, panel)
d = ImageDraw.Draw(out_im)
cx = (box[0] + box[2]) / 2


def centred(s, font, col, top, shadow=True):
    w = d.textlength(s, font=font)
    if shadow:
        d.text((cx - w / 2 + 2, top + 2), s, font=font, fill=(0, 0, 0, 200))
    d.text((cx - w / 2, top), s, font=font, fill=col)


centred("R(ust)PG2D", TITLE, (240, 204, 120, 255), 66)
centred("2D RPG engine & editor", LINE, (238, 230, 214, 255), 146)
centred("free  ·  open source  ·  Windows  ·  macOS  ·  Linux  ·  Web", SMALL, (206, 194, 172, 255), 188, shadow=False)
out_im.convert('RGB').save(out)
