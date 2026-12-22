#!/usr/bin/env bash
# Builds the renderer library of LoomDesktop with another GPUI revision.
set -euo pipefail
name=$1 commit=$2
sudo timeout 90 apt-get update || sudo timeout 90 apt-get update
sudo timeout 500 apt-get install -y --no-install-recommends libfontconfig-dev libwayland-dev libx11-xcb-dev libxcb-randr0-dev libxcb-xfixes0-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config
mkdir -p loom && git -C loom init -q
git -C loom fetch -q --depth 1 https://github.com/TelegramMessenger/Loom.git "$LOOM" && git -C loom checkout -q -f FETCH_HEAD
git init -q gpui && git -C gpui fetch -q --depth 1 "https://github.com/$GITHUB_REPOSITORY.git" "$commit" && git -C gpui checkout -q FETCH_HEAD
git -C gpui log -1 --format='GPUI %h %s'
d="$PWD/gpui/crates"
printf '\n[patch."https://github.com/TelegramMessenger/gpui"]\ngpui = { path = "%s/gpui" }\ngpui_platform = { path = "%s/gpui_platform" }\n' "$d" "$d" >> loom/Devkit/gpui/Cargo.toml
cd loom/Devkit/gpui
cargo rustc --release --lib --crate-type cdylib --features capture --message-format=json-render-diagnostics -- -C "link-arg=-Wl,-soname,libloom_gpui.so" | python3 ../desktop/package-library.py libloom_gpui.so > /tmp/where
strip --strip-debug -o "$GITHUB_WORKSPACE/$name.so" "$(cat /tmp/where)/libloom_gpui.so"
ls -l "$GITHUB_WORKSPACE/$name.so"
