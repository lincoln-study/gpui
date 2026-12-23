#!/usr/bin/env bash
# Sends notifications through GPUI to dunst and prints what dunst shows.
set -euo pipefail
mkdir -p crates/gpui_platform/examples
cp "$lab/notify_once.rs" crates/gpui_platform/examples/notify_once.rs
cargo build --locked -p gpui_platform --example notify_once
Xvfb :7 -screen 0 800x600x24 > /dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb' EXIT
export DISPLAY=:7
dbus-run-session -- bash -euo pipefail -c '
    dunst > /tmp/dunst.log 2>&1 &
    for _ in {1..50}; do dunstctl is-paused > /dev/null 2>&1 && break; sleep 0.1; done
    dunst --version | sed "s/^/SUMMARY /"
    gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications \
        --method org.freedesktop.Notifications.GetCapabilities | sed "s/^/SUMMARY capabilities /"
    while IFS= read -r body; do
        gdbus monitor --session --dest org.freedesktop.Notifications > /dev/null 2>&1 &
        monitor=$!
        timeout 20 target/debug/examples/notify_once "$body"
        kill $monitor
        dunstctl close-all
        sleep 0.3
        shown=$(dunstctl history | jq -r ".data[0][0].message.data" | tail -n 1)
        raw=$(dunstctl history | jq -r ".data[0][0].body.data")
        echo "SUMMARY app: $body => server got: $raw => message: $shown"
    done < "$lab/bodies.txt"
'
