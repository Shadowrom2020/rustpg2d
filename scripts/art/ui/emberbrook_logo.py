# The example's title logo (textures/title_logo.png of the example and the starter library):
# over a tapered rule with an ember. Written at 800 x 200, shown at half size.
import sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops
font_path, out = sys.argv[1], sys.argv[2]
W, H, SS = 800, 200, 3
w, h = W * SS, H * SS
font = ImageFont.truetype(font_path, 104 * SS)
small = ImageFont.truetype(font_path, 84 * SS)
# Small capitals: the first letter taller than the rest.
parts = [("E", font), ("MBERBROOK", small)]
track = 5 * SS
widths = []
for text, f in parts:
    for ch in text:
        widths.append((ch, f, f.getlength(ch)))
total = sum(x[2] for x in widths) + track * (len(widths) - 1)
base = int(118 * SS)
mask = Image.new("L", (w, h), 0)
d = ImageDraw.Draw(mask)
x = (w - total) / 2
for ch, f, cw in widths:
    d.text((x, base), ch, font=f, fill=255, anchor="ls")
    x += cw + track
# The rule under the name: tapered to both ends, a diamond ember in the middle.
rule = Image.new("L", (w, h), 0)
r = ImageDraw.Draw(rule)
cy, half, thick = int(146 * SS), int(300 * SS), 1.6 * SS
r.polygon([(w / 2 - half, cy), (w / 2 - 16 * SS, cy - thick), (w / 2 - 16 * SS, cy + thick)], fill=255)
r.polygon([(w / 2 + half, cy), (w / 2 + 16 * SS, cy - thick), (w / 2 + 16 * SS, cy + thick)], fill=255)
ember = Image.new("L", (w, h), 0)
e = ImageDraw.Draw(ember)
k = 8 * SS
e.polygon([(w / 2, cy - k * 1.5), (w / 2 + k, cy), (w / 2, cy + k * 1.5), (w / 2 - k, cy)], fill=255)
def gradient(stops):
    g = Image.new("RGB", (1, h))
    px = g.load()
    for y in range(h):
        t = y / (h - 1)
        for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
            if t0 <= t <= t1:
                u = (t - t0) / (t1 - t0)
                px[0, y] = tuple(round(a + (b - a) * u) for a, b in zip(c0, c1))
                break
    return g.resize((w, h))
top, bottom = 40 / H, 120 / H
gold = gradient([(0, (255, 244, 205)), (top, (255, 240, 196)), ((top + bottom) / 2, (246, 196, 96)), (bottom, (214, 110, 40)), (1, (214, 110, 40))])
out_img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
shape = ImageChops.lighter(ImageChops.lighter(mask, rule), ember)
# A warm glow behind, then a soft dark shadow, a dark edge, the letters, a light from above.
glow = shape.filter(ImageFilter.GaussianBlur(14 * SS)).point(lambda v: int(v * 0.55))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (255, 120, 30)).split(), glow)))
shadow = ImageChops.offset(shape, 0, 4 * SS).filter(ImageFilter.GaussianBlur(4 * SS)).point(lambda v: int(v * 0.85))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (20, 8, 2)).split(), shadow)))
edge = shape.filter(ImageFilter.MaxFilter(2 * (2 * SS) + 1)).filter(ImageFilter.GaussianBlur(0.6 * SS))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (58, 24, 8)).split(), edge)))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*gold.split(), mask)))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (236, 178, 84)).split(), rule)))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (255, 150, 50)).split(), ember)))
core = ember.filter(ImageFilter.MinFilter(2 * (3 * SS) + 1))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (255, 232, 170)).split(), core)))
# The light from above: the letters' upper edge a little brighter.
hi = ImageChops.subtract(mask, ImageChops.offset(mask, 0, int(1.5 * SS))).filter(ImageFilter.GaussianBlur(0.5 * SS)).point(lambda v: int(v * 0.5))
out_img = Image.alpha_composite(out_img, Image.merge("RGBA", (*Image.new("RGB", (w, h), (255, 255, 240)).split(), hi)))
out_img.resize((W, H), Image.LANCZOS).save(out)
