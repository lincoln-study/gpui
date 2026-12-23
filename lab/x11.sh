#!/usr/bin/env bash
# Runs a command on a virtual X11 display.
unset WAYLAND_DISPLAY
exec xvfb-run -a -s "-screen 0 2560x1600x24" "$@"
