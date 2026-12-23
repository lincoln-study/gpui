"""compare.py NAME LIST PIXELS_PER_EM OURS.ppm CHROME.png OUT.png: the cells that differ most."""
import sys, unicodedata
import numpy as np
from PIL import Image, ImageDraw

Image.MAX_IMAGE_PIXELS = None
name, lines, size, ours, chrome, out = sys.argv[1:]
size = int(size)
cell, columns = size * 5 // 4, 64
lines = [line for line in open(lines, encoding="utf-8").read().split("\n") if line]
ours = np.asarray(Image.open(ours).convert("RGB")).astype(np.int16)
chrome = np.asarray(Image.open(chrome).convert("RGB")).astype(np.int16)
assert ours.shape == chrome.shape, (ours.shape, chrome.shape)


def at(image, i):
    y, x = i // columns * cell, i % columns * cell
    return image[y : y + cell, x : x + cell]


scores, blank_ours, blank_chrome = [], 0, 0
for i in range(len(lines)):
    a, b = at(ours, i), at(chrome, i)
    blank_ours += bool((a == 255).all())
    blank_chrome += bool((b == 255).all())
    inked = max(1, int(((a != 255) | (b != 255)).any(axis=2).sum()))
    # The mean difference over the drawn pixels, and the share of pixels that are clearly different.
    difference = np.abs(a - b).max(axis=2)
    scores.append((difference.sum() / inked, (difference > 64).sum() / inked, i))
means = sorted(score for score, _, _ in scores)
clear = sorted(share for _, share, _ in scores)
print(
    f"SUMMARY {name} at {size} px: {len(lines)} cells, blank here {blank_ours}, blank in Chrome {blank_chrome}; "
    f"mean difference of a cell (of 255): median {means[len(means)//2]:.2f}, 99% {means[len(means)*99//100]:.2f}, most {means[-1]:.2f}; "
    f"pixels off by more than 64: median {clear[len(clear)//2]:.2%}, 99% {clear[len(clear)*99//100]:.2%}, most {clear[-1]:.2%}"
)
# These may differ. Two graphs refer to themselves, so they are drawn from their outlines. The
# shaper doesn't know the newest thumbs yet, so their skin tone is a square in the next cell.
known = ("\U000f1100", "\U000f1101", "\U0001faf9", "\U0001fafa")
unknown = []
for _, share, i in scores:
    if share > 0.05 and not any(text.startswith(known) for text in lines[max(0, i - 1) : i + 1]):
        unknown.append(" ".join(f"{ord(c):04X}" for c in lines[i]))
print(f"SUMMARY {name}: {len(unknown)} cells clearly differ without a known reason {unknown[:20]}")
scores.sort(reverse=True)
worst = scores[:24]
for score, share, i in worst[:12]:
    text = lines[i].split("\t")[-1]
    names = " ".join(f"{ord(c):04X}" for c in text)
    print(f"SUMMARY   {score:.2f} {share:.2%} cell {i} {names} {unicodedata.name(text[0], '')}")
# Each sample: drawn here, drawn by Chrome, their difference times four.
page = Image.new("RGB", (6 * (3 * cell + 10), 4 * (cell + 16)), "gray")
draw = ImageDraw.Draw(page)
for k, (score, share, i) in enumerate(worst):
    x, y = k % 6 * (3 * cell + 10), k // 6 * (cell + 16)
    a, b = at(ours, i), at(chrome, i)
    difference = 255 - np.clip(np.abs(a - b) * 4, 0, 255)
    trio = np.concatenate([a, b, difference], axis=1).astype(np.uint8)
    page.paste(Image.fromarray(trio), (x, y + 14))
    draw.text((x, y), f"{i}: {score:.1f}", "white")
page.save(out)
sys.exit(bool(unknown))
