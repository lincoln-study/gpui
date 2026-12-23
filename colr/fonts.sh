#!/usr/bin/env bash
# Fetches the fonts and lists of the lab: fonts.sh FOLDER
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
raw=https://raw.githubusercontent.com/googlefonts
mkdir -p "$1/bombs" && cd "$1" || exit 1
fetch() { curl -sfL --retry 3 -o "$1" "$2" || echo "SUMMARY no $1"; }
fetch noto.ttf $raw/noto-emoji/main/2D/fonts/Noto-COLRv1.ttf
fetch bitmap.ttf $raw/noto-emoji/main/2D/fonts/NotoColorEmoji.ttf
fetch cff.otf $raw/color-fonts/main/fonts/noto-cff_colr_1.otf
fetch twemoji.otf $raw/color-fonts/main/fonts/twemoji-cff2_colr_1.otf
fetch glyphs.ttf $raw/color-fonts/main/fonts/test_glyphs-glyf_colr_1.ttf
fetch glyphs_unboxed.ttf $raw/color-fonts/main/fonts/test_glyphs-glyf_colr_1_no_cliplist.ttf
fetch glyphs_variable.ttf $raw/color-fonts/main/fonts/test_glyphs-glyf_colr_1_variable.ttf
fetch foldit.ttf "https://raw.githubusercontent.com/google/fonts/main/ofl/foldit/Foldit%5Bwght%5D.ttf"
fetch emoji-test.txt https://unicode.org/Public/emoji/latest/emoji-test.txt
python3 -m venv /tmp/venv && /tmp/venv/bin/pip -q install fonttools numpy pillow
/tmp/venv/bin/python "$here/lists.py" emoji-test.txt glyphs.ttf .
head -400 emoji.txt > some.txt
for weight in 100 400 700 900; do
    for letter in {A..Z} {a..z} {0..9} "&" "?"; do printf '%s\t%s\n' $weight "$letter"; done
done > weights.txt
/tmp/venv/bin/python "$here/bombs.py" bombs
ls -l . bombs
