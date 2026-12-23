#!/usr/bin/env bash
# Checks the painter of color glyphs. Every step runs, and the job fails if one doesn't end as
# expected.
set -uo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
root=$PWD out=/tmp/out fonts=/tmp/fonts painter=/tmp/painter
base=$(git rev-parse HEAD~1)
bad=0
mkdir -p "$out"

step() {
    # step NAME pass|fail COMMAND...
    local name=$1 expected=$2 log=/tmp/step-$1.txt start=$SECONDS result=pass
    shift 2
    "$@" > "$log" 2>&1 || result=fail
    # A build that breaks proves nothing about a test.
    if grep -q "could not compile" "$log" && [[ $name != clippy ]]; then result=broken; fi
    echo "::group::$name"
    cat "$log"
    echo "::endgroup::"
    grep -aE "^(test result|SUMMARY)" "$log"
    if [[ $result != pass ]]; then
        grep -aE "^error|^warning: unused|panicked at|^Diff in" -A14 "$log" | head -100
    fi
    echo "RESULT $name: $result, expected $expected, $((SECONDS - start)) s"
    [[ $result == "$expected" ]] || bad=1
}

fedora() {
    local image=fedora:43
    docker pull -q $image || { image=quay.io/fedora/fedora:43 && docker pull -q $image; }
    docker run --name fedora -d -v "$out:/out" $image sleep 3600 || return
    docker exec fedora dnf install -y -q xorg-x11-server-Xvfb mesa-vulkan-drivers libxkbcommon-x11 \
        libX11-xcb fontconfig google-noto-color-emoji-fonts dejavu-sans-fonts || return
    docker exec fedora sh -c 'cp /usr/share/fonts/google-noto-color-emoji-fonts/*.ttf /out/' || return
    echo "SUMMARY Fedora: $(docker exec fedora rpm -q google-noto-color-emoji-fonts mesa-vulkan-drivers | tr '\n' ' ')"
}

style() {
    local file files status=0
    # Some files of the untouched branch aren't formatted, so look only at ours.
    cargo fmt --all -- --check | sed "s#$root/##" > /tmp/fmt.txt
    files=$(git diff --name-only --diff-filter=d "$base" HEAD)
    for file in $files; do
        echo "changed: $file"
        if grep -q "^Diff in $file:" /tmp/fmt.txt; then
            awk -v file="Diff in $file:" '/^Diff in /{p = index($0, file)} p' /tmp/fmt.txt
            status=1
        fi
    done
    curl -sfL https://github.com/crate-ci/typos/releases/download/v1.40.0/typos-v1.40.0-x86_64-unknown-linux-musl.tar.gz | tar xz -C /tmp ./typos
    ./script/check-todos || status=1
    node script/release-notes check || status=1
    # The font isn't text.
    /tmp/typos --config ./.config/typos.toml $(grep -v "\.ttf$" <<< "$files") || status=1
    return $status
}

lint() {
    local files flags="--locked -p gpui_renderer_wgpu --release --all-targets --all-features"
    cargo clippy $flags -- --deny warnings && return
    # Another crate may have a warning of its own, which hides ours. Then only our files count.
    echo "SUMMARY clippy fails, so look only at the changed files"
    files=$(git diff --name-only --diff-filter=d "$base" HEAD -- '*.rs' | paste -sd '|')
    cargo clippy $flags --message-format short > /tmp/clippy.txt 2>&1 || { cat /tmp/clippy.txt; return 1; }
    ! grep -E "^($files):" /tmp/clippy.txt
}

tests() {
    # Both run, so that a failure upstream in the first doesn't hide the second.
    local status=0
    cargo test --locked -p gpui_renderer_wgpu || status=1
    cargo test --locked -p gpui_platform --test text_system || status=1
    return $status
}

web() {
    rustup target add wasm32-unknown-unknown &&
        cargo check --locked -p gpui_platform_web --no-default-features --target wasm32-unknown-unknown
}

window() {
    # window NAME: builds a window with emoji, for the pictures.
    mkdir -p crates/gpui_platform/examples &&
        cp "$lab/emoji_window.rs" crates/gpui_platform/examples/ &&
        cargo build --locked -p gpui_platform --features x11 --example emoji_window &&
        cp target/debug/examples/emoji_window "$out/window-$1"
}

sheet() {
    mkdir -p crates/gpui_renderer_wgpu/examples &&
        cp "$lab/emoji_sheet.rs" crates/gpui_renderer_wgpu/examples/ &&
        cargo build --locked -p gpui_renderer_wgpu --example emoji_sheet &&
        cp target/debug/examples/emoji_sheet "$out/sheet"
}

untested() {
    # The new test of the text system without the check for TrueType outlines.
    sed -i 's/face.is_ok_and(|face| face.glyf().is_ok())/face.is_ok()/' crates/gpui_renderer_wgpu/src/cosmic_text_system.rs
    ! git diff --quiet -- crates/gpui_renderer_wgpu || return 0
    cargo test --locked -p gpui_renderer_wgpu paint_graph_without
}

before() {
    # The new test with the old renderer.
    git checkout -q "$base" -- crates/gpui_renderer_wgpu Cargo.lock || return 0
    rm -f crates/gpui_renderer_wgpu/src/paint_graph.rs crates/gpui_renderer_wgpu/examples/emoji_sheet.rs
    cargo test --locked -p gpui_platform --test text_system colr_v1
}

painter_tests() {
    (cd "$painter" && cargo test && python3 "$lab/mutate.py" src/paint_graph.rs)
}

painter_build() {
    (cd "$painter" && cargo build --release && cargo build --profile checked)
}

compare() {
    # compare NAME FONT LIST SIZE [FAMILY]: draws the list here and with Chrome.
    "$out/sheet" "$fonts/$2" "$fonts/$3" "$4" "$out/$1.ppm" "${5:-}" &&
        python3 "$lab/chrome_sheet.py" "$fonts/$2" "$fonts/$3" "$4" "$out/$1.chrome.png" &&
        /tmp/venv/bin/python "$lab/compare.py" "$1" "$fonts/$3" "$4" "$out/$1.ppm" "$out/$1.chrome.png" "$out/$1.worst.png"
}

comparison() {
    local status=0
    echo "SUMMARY $(google-chrome --version)"
    compare emoji64 emoji.ttf emoji.txt 64 || status=1
    compare emoji20 emoji.ttf emoji.txt 20 || status=1
    compare glyphs glyphs.ttf glyphs.txt 128 || status=1
    compare unboxed glyphs_unboxed.ttf glyphs.txt 64 || status=1
    compare weights foldit.ttf weights.txt 64 Foldit || status=1
    return $status
}

timing() {
    local size status=0 run=$painter/target/release/painter
    "$run" none "$fonts/bitmap.ttf" 32 || status=1
    for size in 16 32 128 512 1024; do
        "$run" all "$fonts/emoji.ttf" $size > /tmp/all.txt || status=1
        cat /tmp/all.txt
        # No real emoji of a usual size may be over a limit.
        grep -q "refused {}" /tmp/all.txt || [[ $size == 1024 ]] || status=1
    done
    return $status
}

hostile() {
    local font size status=0
    for font in bombs.ttf bombs_unboxed.ttf steps.otf; do
        for size in 32 1024; do
            timeout 300 "$painter/target/release/painter" all "$fonts/bombs/$font" $size ||
                { echo "SUMMARY $font at $size px failed with $?"; status=1; }
        done
    done
    return $status
}

fuzz() {
    local font pid status=0 pids=()
    for font in glyphs glyphs_unboxed glyphs_variable; do
        timeout 300 "$painter/target/checked/painter" fuzz 60 16 "$fonts/$font.ttf" > "/tmp/fuzz-$font.txt" 2>&1 &
        pids+=($!)
    done
    timeout 300 "$painter/target/checked/painter" all "$fonts/bombs/bombs_unboxed.ttf" 16 > /tmp/fuzz-bombs.txt 2>&1 &
    pids+=($!)
    for pid in "${pids[@]}"; do
        wait "$pid" || { echo "SUMMARY failed with $?"; status=1; }
    done
    cat /tmp/fuzz-*.txt
    return $status
}

pictures() {
    local name here=/tmp/here
    cp "$lab/picture.sh" "$out/"
    docker exec fedora sh -c 'ldd /out/window-after | grep "not found"'
    for name in before after; do
        docker exec fedora sh /out/picture.sh $name
        head -c 1500 "$out/$name.txt"
    done
    /tmp/venv/bin/python "$lab/side_by_side.py" "$out/before.xwd" "$out/after.xwd" "$out/before_after.png" && return
    echo "SUMMARY no picture from Fedora, so take it on this machine with the same font"
    mkdir -p "$here/fonts"
    cp "$out/picture.sh" "$out/window-before" "$out/window-after" "$here/"
    cp "$fonts/emoji.ttf" /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf "$here/fonts/"
    printf '<?xml version="1.0"?><fontconfig><dir>%s</dir></fontconfig>' "$here/fonts" > "$here/fonts.conf"
    for name in before after; do
        FONTCONFIG_FILE=$here/fonts.conf sh "$here/picture.sh" $name
        head -c 1500 "$here/$name.txt"
    done
    /tmp/venv/bin/python "$lab/side_by_side.py" "$here/before.xwd" "$here/after.xwd" "$out/before_after.png"
}

bash "$lab/fonts.sh" "$fonts" > /tmp/fonts.txt 2>&1 &
fonts_ready=$!
fedora > /tmp/fedora.txt 2>&1 &
fedora_ready=$!

step style pass style
step clippy pass lint
step tests pass tests
step web pass web
step window-after pass window after
step sheet pass sheet
bash "$lab/painter.sh" "$root" "$painter" || bad=1
step untested fail untested
step before fail before
step window-before pass window before
step painter-tests pass painter_tests
step painter-build pass painter_build

wait "$fonts_ready"
cat /tmp/fonts.txt
wait "$fedora_ready"
cat /tmp/fedora.txt
cp "$out/Noto-COLRv1.ttf" "$fonts/emoji.ttf" || cp "$fonts/noto.ttf" "$fonts/emoji.ttf"
echo "SUMMARY the emoji font is $(sha256sum "$fonts/emoji.ttf" | cut -c1-12), the newest one is $(sha256sum "$fonts/noto.ttf" | cut -c1-12)"
step comparison pass comparison
step timing pass timing
step hostile pass hostile
step fuzz pass fuzz
step pictures pass pictures
mkdir -p /tmp/results
cp "$out"/before_after.png "$out"/*.worst.png /tmp/step-*.txt /tmp/results/
exit $bad
