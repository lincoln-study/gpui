#!/usr/bin/env bash
# Draws color glyphs with the text system and with Chrome, compares them and measures the work.
set -uo pipefail
here=$lab/colr out=/tmp/out fonts=/tmp/fonts
mkdir -p "$out"
# Building with the release profile of the project takes too long here.
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0

prepare_fedora() {
    docker run --name fedora -d -v "$out:/out" fedora:43 sleep 3000
    docker exec fedora dnf install -y -q xorg-x11-server-Xvfb mesa-vulkan-drivers libxkbcommon-x11 \
        libwayland-client fontconfig google-noto-color-emoji-fonts dejavu-sans-fonts ImageMagick
    docker exec fedora sh -c 'cp /usr/share/fonts/google-noto-color-emoji-fonts/*.ttf /out/'
    echo "SUMMARY $(docker exec fedora rpm -q google-noto-color-emoji-fonts mesa-vulkan-drivers | tr '\n' ' ')"
}
bash "$here/fonts.sh" "$fonts" > /tmp/fonts.txt 2>&1 &
fonts_ready=$!
prepare_fedora > /tmp/fedora.txt 2>&1 &
fedora_ready=$!

build() {
    # $1 is before or after.
    mkdir -p crates/gpui_renderer_wgpu/examples crates/gpui_platform/examples
    cp "$here/emoji_memory.rs" crates/gpui_renderer_wgpu/examples/
    cp "$here/emoji_window.rs" crates/gpui_platform/examples/
    cargo build --locked --release -p gpui_renderer_wgpu --example emoji_memory || return
    cargo build --locked --release -p gpui_platform --no-default-features --features x11 --example emoji_window ||
        echo "SUMMARY no window example $1"
    for name in emoji_memory emoji_window; do
        cp "target/release/examples/$name" "$out/$name-$1" && strip "$out/$name-$1" || continue
        echo "SUMMARY $name $1: $(stat -c %s "$out/$name-$1") bytes stripped"
    done
}
build after || exit 1
python3 "$here/patch.py" || exit 1
cp "$here/colr_lab.rs" crates/gpui_renderer_wgpu/examples/
cargo build --locked --release -p gpui_renderer_wgpu --example colr_lab || exit 1
cp target/release/examples/colr_lab "$out/lab"
git checkout -q -f "$base" && git clean -fdq -e target
build before || exit 1
wait "$fonts_ready"; cat /tmp/fonts.txt
wait "$fedora_ready"; cat /tmp/fedora.txt
cp "$out/Noto-COLRv1.ttf" "$fonts/fedora.ttf"
echo "SUMMARY $(google-chrome --version); the font of Fedora: $(sha256sum "$fonts/fedora.ttf" "$fonts/noto.ttf" | cut -c1-12 | tr '\n' ' ')"

show() {
    echo "PICTURE $1"
    base64 -w 100 "$out/$1"
    echo "END PICTURE"
}
compare() {
    # $1 is the name, $2 the font, $3 the list, $4 the size and $5 the family.
    "$out/lab" sheet "$fonts/$2" "$fonts/$3" "$4" "$out/$1.ppm" "${5:-}" &&
        python3 "$here/chrome_sheet.py" "$fonts/$2" "$fonts/$3" "$4" "$out/$1.chrome.png" &&
        /tmp/venv/bin/python "$here/compare.py" "$1" "$fonts/$3" "$4" "$out/$1.ppm" "$out/$1.chrome.png" "$out/$1.worst.png"
}
compare emoji64 fedora.ttf emoji.txt 64
compare emoji20 fedora.ttf emoji.txt 20
compare newest noto.ttf emoji.txt 64
compare glyphs glyphs.ttf glyphs.txt 128
compare glyphs_unboxed glyphs_unboxed.ttf glyphs.txt 64
compare glyphs_variable glyphs_variable.ttf glyphs.txt 64
compare weights foldit.ttf weights.txt 64 Foldit

for size in 16 32 64 128; do
    "$out/lab" time "$fonts/fedora.ttf" "$fonts/emoji.txt" $size
    "$out/lab" time "$fonts/bitmap.ttf" "$fonts/emoji.txt" $size
done
for font in fedora.ttf cff.otf twemoji.otf glyphs.ttf glyphs_variable.ttf; do
    for size in 32 128; do
        echo "SUMMARY $font"
        "$out/lab" all "$fonts/$font" $size
    done
done
echo "SUMMARY fedora.ttf"
"$out/lab" all "$fonts/fedora.ttf" 512
for font in bombs.ttf bombs_unboxed.ttf steps.otf; do
    for size in 32 1024; do
        echo "SUMMARY $font"
        # The peak memory in kB comes last.
        timeout 200 /usr/bin/time -f "SUMMARY peak %M kB, %e s" "$out/lab" all "$fonts/bombs/$font" $size || echo "SUMMARY failed with $?"
    done
done

# The bitmap font of other distributions.
python3 "$here/memory.py" "$out/emoji_memory-before" "$out/emoji_memory-after"
fc-list | grep -i emoji
echo "SUMMARY the same on Fedora"
docker cp "$here/memory.py" fedora:/memory.py
docker exec fedora python3 /memory.py /out/emoji_memory-before /out/emoji_memory-after

for name in before after; do
    docker exec -e LIBGL_ALWAYS_SOFTWARE=1 -e DISPLAY=:9 -e RUST_LOG=warn fedora bash -c "
        Xvfb :9 -screen 0 480x200x24 > /dev/null 2>&1 & server=\$!
        sleep 2
        /out/emoji_window-$name > /out/$name.txt 2>&1 & app=\$!
        sleep 6
        import -window root /out/$name.png
        kill \$app; sleep 1; kill \$server; sleep 1"
    head -c 1500 "$out/$name.txt"
done
/tmp/venv/bin/python "$here/side_by_side.py" "$out/before.png" "$out/after.png" "$out/before_after.png"
show before_after.png
show emoji64.worst.png
show glyphs.worst.png
show weights.worst.png
