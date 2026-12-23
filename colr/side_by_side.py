"""side_by_side.py BEFORE AFTER OUT: two pictures of a window next to each other with labels."""
import sys
from PIL import Image, ImageDraw, ImageFont

before, after = (Image.open(path).convert("RGB") for path in sys.argv[1:3])
gap, top = 16, 34
page = Image.new("RGB", (before.width + after.width + 3 * gap, before.height + top + gap), (232, 234, 238))
draw = ImageDraw.Draw(page)
font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 16)
for picture, label, x in ((before, "Before", gap), (after, "After", before.width + 2 * gap)):
    draw.text((x, 8), label, (40, 44, 52), font=font)
    page.paste(picture, (x, top))
page.save(sys.argv[3], optimize=True)
