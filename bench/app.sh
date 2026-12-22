#!/usr/bin/env bash
# Builds LoomDesktop with the GPUI revision that Loom uses.
set -euo pipefail
sudo timeout 90 apt-get update || sudo timeout 90 apt-get update
sudo timeout 600 apt-get install -y --no-install-recommends ffmpeg libfontconfig-dev libwayland-dev libx11-xcb-dev libxcb-randr0-dev libxcb-xfixes0-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config binutils libc6-dev libcurl4-openssl-dev libedit2 libgcc-13-dev libncurses-dev libpython3-dev libsqlite3-0 libstdc++-13-dev libxml2-dev libz3-dev tzdata zlib1g-dev
version=6.2.3
case "$(uname -m)" in
  aarch64) platform=ubuntu24.04-aarch64; folder=ubuntu2404-aarch64 ;;
  *) platform=ubuntu24.04; folder=ubuntu2404 ;;
esac
release=swift-$version-RELEASE
curl -fsSL --retry 3 -o /tmp/swift.tar.gz "https://download.swift.org/swift-$version-release/$folder/$release/$release-$platform.tar.gz"
sudo mkdir -p /opt/swift && sudo tar xzf /tmp/swift.tar.gz -C /opt/swift --strip-components=2
export PATH="/opt/swift/bin:$PATH"
swift --version
git init -q loom && cd loom
git fetch -q --depth 1 https://github.com/TelegramMessenger/Loom.git "$LOOM" && git checkout -q FETCH_HEAD
git log -1 --format='Loom %h %s'
cd Devkit/desktop
./package.sh
cp dist/LoomDesktop.tar.gz "$GITHUB_WORKSPACE/app.tar.gz"
