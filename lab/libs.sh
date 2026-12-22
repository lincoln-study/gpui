#!/usr/bin/env bash
# Builds the renderer library of LoomDesktop from the base and with each patch: libs.sh NAME ...
set -euo pipefail
sudo timeout 90 apt-get update || sudo timeout 90 apt-get update
sudo timeout 500 apt-get install -y --no-install-recommends libfontconfig-dev libwayland-dev libx11-xcb-dev libxcb-randr0-dev libxcb-xfixes0-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config
here=$PWD; mkdir -p libs; cd "$RUNNER_TEMP"
fetch() { git init -q "$1"; git -C "$1" fetch -q --depth 1 "https://github.com/TelegramMessenger/$2.git" "$3"; git -C "$1" checkout -q FETCH_HEAD; git -C "$1" log -1 --format="$2 %h %s"; }
fetch loom Loom "$LOOM"; fetch gpui gpui "$BASE"
d="$PWD/gpui/crates"
printf '\n[patch."https://github.com/TelegramMessenger/gpui"]\ngpui = { path = "%s/gpui" }\ngpui_platform = { path = "%s/gpui_platform" }\n' "$d" "$d" >> loom/Devkit/gpui/Cargo.toml
cd loom/Devkit/gpui
for name in base "$@"; do
  git -C "$d/.." checkout -q -- .
  [ "$name" = base ] || git -C "$d/.." apply "$here/lab/$name.patch"
  git -C "$d/.." diff --stat
  began=$SECONDS
  cargo rustc --release --lib --crate-type cdylib --features capture --message-format=json-render-diagnostics -- -C "link-arg=-Wl,-soname,libloom_gpui.so" | python3 ../desktop/package-library.py libloom_gpui.so > /tmp/where
  strip --strip-debug -o "$here/libs/$name.so" "$(cat /tmp/where)/libloom_gpui.so"
  echo "=== $name took $((SECONDS - began)) s: $(sha256sum "$here/libs/$name.so")"
done
[ "$(sha256sum "$here"/libs/*.so | cut -d' ' -f1 | sort -u | wc -l)" = $(( $# + 1 )) ]
