#!/usr/bin/env bash
# Unpacks the app once per renderer library.
set -euo pipefail
sudo timeout 90 apt-get update || sudo timeout 90 apt-get update
sudo timeout 600 apt-get install -y --no-install-recommends libfontconfig1 libxkbcommon-x11-0 mesa-vulkan-drivers xvfb sway grim imagemagick ffmpeg xdotool x11-utils openbox
mkdir -p unpacked apps out && tar xzf app.tar.gz -C unpacked
for library in *.so; do
  name=${library%.so}
  cp -a unpacked/LoomDesktop "apps/$name" && cp "$library" "apps/$name/libloom_gpui.so"
done
ls apps; nproc; dpkg -s mesa-vulkan-drivers | grep Version; grep -m1 "model name" /proc/cpuinfo || lscpu | grep -i "model name"
