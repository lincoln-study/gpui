"""side_by_side.py BEFORE.xwd AFTER.xwd OUT.png: two copies of a screen next to each other with labels."""
import struct, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont


def screen(path):
    data = open(path, "rb").read()
    # The dump starts with 25 big endian numbers, then come a name and the color map.
    header = struct.unpack(">25I", data[:100])
    width, height, row, colors = header[4], header[5], header[12], header[19]
    start = header[0] + colors * 12
    pixels = np.frombuffer(data, np.uint8, height * row, start).reshape(height, row // 4, 4)
    # Blue, green, red and an unused byte.
    return Image.fromarray(pixels[:, :width, 2::-1].copy())


before, after = (screen(path) for path in sys.argv[1:3])
colors = [len(picture.getcolors(1 << 24)) for picture in (before, after)]
print(f"SUMMARY pictures of {before.size} and {after.size} with {colors[0]} and {colors[1]} colors")
gap, top = 16, 34
page = Image.new("RGB", (before.width + after.width + 3 * gap, before.height + top + gap), (232, 234, 238))
draw = ImageDraw.Draw(page)
try:
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 16)
except OSError:
    font = ImageFont.load_default(16)
for picture, label, x in ((before, "Before", gap), (after, "After", before.width + 2 * gap)):
    draw.text((x, 8), label, (40, 44, 52), font=font)
    page.paste(picture, (x, top))
page.save(sys.argv[3], optimize=True)
# A window without emoji has only shades of gray.
sys.exit(colors[1] < 200)
