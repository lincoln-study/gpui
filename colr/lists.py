"""lists.py EMOJI_TEST TEST_FONT FOLDER: writes the texts to draw, one per line."""
import sys
from fontTools.ttLib import TTFont

emoji_test, test_font, folder = sys.argv[1:]
emoji = []
for line in open(emoji_test, encoding="utf-8"):
    if "; fully-qualified" in line:
        emoji.append("".join(chr(int(code, 16)) for code in line.split(";")[0].split()))
open(folder + "/emoji.txt", "w", encoding="utf-8", newline="\n").write("\n".join(emoji) + "\n")
font = TTFont(test_font)
colr = font["COLR"].table
glyphs = {record.BaseGlyph for record in colr.BaseGlyphList.BaseGlyphPaintRecord}
characters = [chr(code) for code, name in sorted(font.getBestCmap().items()) if name in glyphs]
open(folder + "/glyphs.txt", "w", encoding="utf-8", newline="\n").write("\n".join(characters) + "\n")
print(f"SUMMARY {len(emoji)} emoji, {len(characters)} of {len(glyphs)} test glyphs have a character")
