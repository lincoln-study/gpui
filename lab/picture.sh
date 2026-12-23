#!/bin/sh
# picture.sh NAME: starts window-NAME on a display of its own and copies the screen to NAME.xwd.
out=$(dirname "$0")
Xvfb :9 -screen 0 480x200x24 -nolisten tcp -fbdir "$out" > "$out/xvfb.txt" 2>&1 &
server=$!
sleep 2
DISPLAY=:9 LIBGL_ALWAYS_SOFTWARE=1 "$out/window-$1" > "$out/$1.txt" 2>&1 &
app=$!
sleep 12
cp "$out/Xvfb_screen0" "$out/$1.xwd"
chmod a+r "$out/$1.xwd" "$out/$1.txt"
kill $app $server
sleep 1
