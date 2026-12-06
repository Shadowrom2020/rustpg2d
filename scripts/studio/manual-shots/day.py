"""The maps chapter's picture of the square from morning to night (Documentation/images/game-3d-day.webp):
   the four shots game/3d-day.txt takes (7, 12, 18 and 23 o'clock), each a 914 x 514 part of the
   shot (the fish stall and the houses beside it) made 640 x 360, in a 1280 x 720 grid (7 and 12
   above, 18 and 23 below).
   day.py OUT_DIR OUT.webp   (OUT_DIR: the shots' folder, SCRATCH/out)"""
import sys
from PIL import Image
d, out = sys.argv[1], sys.argv[2]
grid = Image.new('RGB', (1280, 720))
for k, hour in enumerate((7, 12, 18, 23)):
    im = Image.open(f'{d}/day-{hour}.png').convert('RGB').crop((180, 196, 1094, 710)).resize((640, 360), Image.LANCZOS)
    grid.paste(im, ((k % 2) * 640, (k // 2) * 360))
grid.save(out, 'WEBP', lossless=True, method=6)
