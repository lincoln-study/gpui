#!/usr/bin/env bash
# One folder of the app per library. HEAD_LIB is compared as "head".
set -euo pipefail
sudo timeout 120 apt-get update || sudo timeout 120 apt-get update
sudo timeout 900 apt-get install -y --no-install-recommends ffmpeg grim imagemagick libegl1 libfontconfig1 libxkbcommon-x11-0 mesa-vulkan-drivers sway xauth xvfb
mkdir unpacked && tar xzf app.tar.gz -C unpacked
for library in libs/*.so; do
  name=$(basename "$library" .so); mkdir "$name"
  cp -a unpacked/LoomDesktop "$name/" && cp "$library" "$name/LoomDesktop/libloom_gpui.so"
done
ln -s "$HEAD_LIB" head
sha256sum ./*/LoomDesktop/libloom_gpui.so; nproc; ls /usr/share/vulkan/icd.d; ls /dev/dri /sys/class/drm || true
