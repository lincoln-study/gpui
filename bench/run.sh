#!/usr/bin/env bash
# Runs a script on a virtual X11 or Wayland display.
set -uo pipefail
display=$1 script=$2; shift 2
unset DISPLAY WAYLAND_DISPLAY
if [ "$script" = window ]; then
  if [ "$display" = x11 ]; then exec xvfb-run -a -s "-screen 0 1280x900x24" python3 -I bench/window.py "$@"; fi
  exec bash bench/window_wayland.sh "$@"
fi
if [ "$display" = x11 ]; then
  exec xvfb-run -a -s "-screen 0 2560x1600x24" python3 -I "bench/$script.py" "$@"
fi
export XDG_RUNTIME_DIR=$(mktemp -d) WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
printf 'xwayland disable\noutput HEADLESS-1 resolution 2560x1600\ndefault_border none\nfor_window [app_id=".*"] floating enable\nfor_window [title=".*"] floating enable\n' > /tmp/sway.conf
sway -c /tmp/sway.conf > /tmp/sway.log 2>&1 &
sway=$!
for _ in $(seq 50); do s=$(ls "$XDG_RUNTIME_DIR" | grep -m1 -E '^wayland-[0-9]+$'); [ -n "$s" ] && break; sleep 0.2; done
[ -n "${s:-}" ] || { cat /tmp/sway.log; exit 1; }
WAYLAND_DISPLAY=$s python3 -I "bench/$script.py" "$@"
status=$?
kill $sway
exit $status
