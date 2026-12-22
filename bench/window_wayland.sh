#!/usr/bin/env bash
# Compares pictures of a window while it is used on Wayland: window_wayland.sh BASE,CHANGED
set -uo pipefail
unset DISPLAY WAYLAND_DISPLAY
base=${1%,*} changed=${1#*,}
sudo timeout 600 apt-get install -y --no-install-recommends libwayland-dev libwayland-bin wtype gcc > /dev/null
x=bench/vp.xml
wayland-scanner client-header $x /tmp/vp.h && wayland-scanner private-code $x /tmp/vp.c && cc -I/tmp bench/hand.c /tmp/vp.c -lwayland-client -o /tmp/hand || exit 1
export XDG_RUNTIME_DIR=$(mktemp -d) WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 LIBGL_ALWAYS_SOFTWARE=1
printf 'xwayland disable\noutput HEADLESS-1 resolution 900x700\ndefault_border none\nseat seat0 fallback true\n' > /tmp/sway.conf
sway -c /tmp/sway.conf > /tmp/sway.log 2>&1 &
for _ in $(seq 50); do s=$(ls "$XDG_RUNTIME_DIR" | grep -m1 -E '^wayland-[0-9]+$'); [ -n "$s" ] && break; sleep 0.2; done
[ -n "${s:-}" ] || { cat /tmp/sway.log; exit 1; }
export WAYLAND_DISPLAY=$s
export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*.sock | head -1)
shots=$PWD/out/shots; mkdir -p $shots
mkfifo /tmp/hand.in; /tmp/hand 900 700 < /tmp/hand.in & exec 9> /tmp/hand.in
click() { echo "m $1 $2" >&9; sleep 0.2; echo d >&9; sleep 0.1; echo u >&9; sleep 0.3; }
# The caret blinks, so every stage is a few pictures.
shot() { echo "m 880 20" >&9; sleep 0.8; for i in 0 1 2 3 4 5; do grim $shots/$1-$2-$i.png; sleep 0.13; done; }
for k in warm base again changed; do
  d=$base; [ $k = changed ] && d=$changed
  (cd apps/$d && exec ./LoomDesktop demo/welcome.loom --size 520x760) 2> $shots/$k.err & p=$!
  sleep 5; [ $k = warm ] && { pkill -x LoomDesktop; wait $p 2>/dev/null; sleep 1; continue; }
  shot $k start
  for _ in 1 2 3; do click 66 210; done; shot $k clicks
  for i in $(seq 30); do echo "m $((60 + i * 12)) $((150 + i * 14))" >&9; sleep 0.02; done; shot $k hover
  click 220 210; wtype -s 700 -d 40 abc -s 300; shot $k typed
  swaymsg -q workspace 2; sleep 1; swaymsg -q workspace 1; sleep 1; shot $k back
  swaymsg -q output HEADLESS-1 resolution 1000x800; sleep 2; shot $k resized
  click 60 184; shot $k again-clicked
  swaymsg -q output HEADLESS-1 resolution 900x700; sleep 1
  kill -0 $p && echo "WAY $k alive"; pkill -x LoomDesktop; wait $p 2>/dev/null; sleep 1
done
exec 9>&-
best() { local low=999999999 n a b; for a in $shots/$1-$3-*.png; do for b in $shots/$2-$3-*.png; do n=$(compare -metric AE $a $b null: 2>&1 | awk '{printf "%d", $1}'); [ "$n" -lt "$low" ] && low=$n; [ "$low" = 0 ] && { echo 0; return; }; done; done; echo $low; }
bad=0; before=start
for stage in start clicks hover typed back resized again-clicked; do
  c=$(best base changed $stage)
  echo "WAY $stage base-vs-base=$(best base again $stage) base-vs-changed=$c changed-since-last-stage=$(compare -metric AE $shots/changed-$before-0.png $shots/changed-$stage-0.png null: 2>&1 | head -1)"; [ "$c" = 0 ] || bad=1; before=$stage
done
exit $bad
