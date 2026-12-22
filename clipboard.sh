#!/usr/bin/env bash
# Copies a text with a GPUI application, quits it and pastes, next to real clipboard managers.
set -uo pipefail
mkdir -p crates/gpui_platform/examples
cp "$lab/copy_and_quit.rs" crates/gpui_platform/examples/
cargo build --locked -p gpui_platform --no-default-features --features x11 --example copy_and_quit || exit 1
app=$PWD/target/debug/examples/copy_and_quit
export app
paste_after_quit() {
    # $1 is the command of the clipboard manager.
    xvfb-run -a -s "-screen 0 800x600x24" dbus-run-session -- bash -c '
        if [[ -n $1 ]]; then
            $1 > /tmp/manager.txt 2>&1 &
            sleep 4
            kill -0 $! 2> /dev/null || { echo "the manager stopped: $(tail -c 300 /tmp/manager.txt)"; exit; }
        fi
        start=$(date +%s%N)
        RUST_LOG=warn timeout 20 "$app" > /tmp/app.txt 2>&1 || echo "the application failed with $?: $(tail -c 300 /tmp/app.txt)"
        echo "ran $(( ($(date +%s%N) - start) / 1000000 )) ms,"
        grep -o "Could not hand.*" /tmp/app.txt
        echo "pasted: $(timeout 10 xclip -o -selection clipboard 2>&1)"
    ' bash "$1" 2> /dev/null
}
csd=$(ls /usr/lib/*/cinnamon-settings-daemon/csd-clipboard /usr/libexec/csd-clipboard 2> /dev/null | head -1)
msd=$(ls /usr/bin/mate-settings-daemon /usr/lib/*/mate-settings-daemon /usr/libexec/mate-settings-daemon 2> /dev/null | head -1)
echo "SUMMARY no manager: $(paste_after_quit '' | tr '\n' ' ')"
echo "SUMMARY Cinnamon ($csd): $(paste_after_quit "$csd" | tr '\n' ' ')"
echo "SUMMARY MATE ($msd): $(paste_after_quit "$msd" | tr '\n' ' ')"
echo "SUMMARY Xfce: $(paste_after_quit 'xfsettingsd --no-daemon' | tr '\n' ' ')"
echo "SUMMARY versions: $(dpkg-query -W -f '${Package} ${Version}, ' cinnamon-settings-daemon mate-settings-daemon xfce4-settings 2> /dev/null)"
