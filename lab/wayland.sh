#!/usr/bin/env bash
# Runs a command in a headless sway that composites on the processor.
set -uo pipefail
unset DISPLAY WAYLAND_DISPLAY
XDG_RUNTIME_DIR=$(mktemp -d); export XDG_RUNTIME_DIR
printf 'xwayland disable\noutput HEADLESS-1 resolution 2560x1600\ndefault_border none\ndefault_floating_border none\nfor_window [app_id=".*"] floating enable\n' > "$XDG_RUNTIME_DIR/sway.conf"
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c "$XDG_RUNTIME_DIR/sway.conf" > "$XDG_RUNTIME_DIR/sway.log" 2>&1 & sway=$!
for _ in $(seq 100); do
  for socket in "$XDG_RUNTIME_DIR"/wayland-*; do [ -S "$socket" ] && export WAYLAND_DISPLAY="${socket##*/}"; done
  [ -n "${WAYLAND_DISPLAY:-}" ] && break
  sleep 0.1
done
[ -n "${WAYLAND_DISPLAY:-}" ] || { cat "$XDG_RUNTIME_DIR/sway.log"; exit 1; }
"$@"; status=$?
kill "$sway"
exit "$status"
