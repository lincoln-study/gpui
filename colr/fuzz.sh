#!/usr/bin/env bash
# Draws damaged and hostile fonts in a build that checks for overflow and failed assertions.
set -uo pipefail
here=$lab/colr fonts=/tmp/fonts
bash "$here/fonts.sh" "$fonts" > /tmp/fonts.txt 2>&1 &
python3 "$here/patch.py" || exit 1
mkdir -p crates/gpui_renderer_wgpu/examples
cp "$here/colr_lab.rs" crates/gpui_renderer_wgpu/examples/
cargo build --locked -p gpui_renderer_wgpu --example colr_lab || exit 1
wait; cat /tmp/fonts.txt
echo "SUMMARY in the dev profile:"
target/debug/examples/colr_lab time "$fonts/noto.ttf" "$fonts/some.txt" 32
target/debug/examples/colr_lab time "$fonts/bitmap.ttf" "$fonts/some.txt" 32
cargo build --locked -p gpui_renderer_wgpu --example colr_lab \
    --config 'profile.dev.package.tiny-skia.opt-level=2' --config 'profile.dev.package.tiny-skia-path.opt-level=2' || exit 1
echo "SUMMARY in the dev profile with tiny-skia optimized:"
target/debug/examples/colr_lab time "$fonts/noto.ttf" "$fonts/some.txt" 32
status=0
pids=()
for font in glyphs glyphs_unboxed glyphs_variable; do
    timeout 300 target/debug/examples/colr_lab fuzz 60 16 "$fonts/$font.ttf" > "/tmp/fuzz-$font.txt" 2>&1 &
    pids+=($!)
done
for font in bombs.ttf bombs_unboxed.ttf; do
    timeout 300 target/debug/examples/colr_lab all "$fonts/bombs/$font" 16 > "/tmp/fuzz-$font.txt" 2>&1 &
    pids+=($!)
done
for pid in "${pids[@]}"; do
    wait "$pid" || { echo "SUMMARY failed with $?"; status=1; }
done
tail -n 30 /tmp/fuzz-*.txt
exit $status
