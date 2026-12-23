#!/usr/bin/env bash
# Builds the renderer library of LoomDesktop from the base and from a branch: build.sh BRANCH
set -euo pipefail
branch=$1 here=$PWD
mkdir -p libs && cd "$RUNNER_TEMP"
git init -q loom
git -C loom fetch -q --depth 1 https://github.com/TelegramMessenger/Loom.git "$LOOM"
git -C loom checkout -q FETCH_HEAD
git init -q gpui
git -C gpui fetch -q --depth 100 https://github.com/TelegramMessenger/gpui.git telegram:upstream
git -C gpui fetch -q --depth 100 "https://github.com/$GITHUB_REPOSITORY.git" "$branch:after"
before=$(git -C gpui merge-base upstream after)
d="$PWD/gpui/crates"
git -C gpui checkout -q "$before"
printf '\n[patch."https://github.com/TelegramMessenger/gpui"]\ngpui = { path = "%s/gpui" }\ngpui_platform = { path = "%s/gpui_platform" }\n' "$d" "$d" >> loom/Devkit/gpui/Cargo.toml
cd loom/Devkit/gpui
for name in before after; do
    [[ $name == before ]] || git -C "$d/.." checkout -q after
    git -C "$d/.." log -1 --format="$name %h %s"
    cargo rustc --release --lib --crate-type cdylib --features capture --message-format=json-render-diagnostics -- \
        -C "link-arg=-Wl,-soname,libloom_gpui.so" | python3 ../desktop/package-library.py libloom_gpui.so > /tmp/where
    strip --strip-debug -o "$here/libs/$name.so" "$(cat /tmp/where)/libloom_gpui.so"
    echo "SUMMARY library $name: $(stat -c %s "$here/libs/$name.so") bytes"
done
cd "$here"
mkdir -p unpacked && tar xzf app.tar.gz -C unpacked
for name in before after; do
    mkdir "$name" && cp -a unpacked/LoomDesktop "$name/"
    cp "libs/$name.so" "$name/LoomDesktop/libloom_gpui.so"
done
