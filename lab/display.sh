#!/usr/bin/env bash
# Runs upstream's display tests: display.sh x11|wayland new|old
set -uo pipefail
backend=$1 system=$2 bad=0
tests() {
  bash .github/scripts/linux-window-tests.sh "$backend" > /tmp/out.txt 2>&1
  status=$?
  grep -E "isolated_display|^test .*FAILED|^test result|panicked|loaded |signal:|disabled by env|^error" /tmp/out.txt | cut -c1-400 | head -40
  echo "=== $1: status $status, $(( SECONDS - began )) s"
}
expect() { if [ "$status" != "$1" ]; then echo "=== WRONG: expected $1"; tail -60 /tmp/out.txt; bad=1; fi; }
took() { began=$SECONDS; }
dpkg -l libvulkan1 mesa-vulkan-drivers libegl1 2>/dev/null | tail -3
ls /usr/share/vulkan/icd.d /usr/lib/x86_64-linux-gnu/libvulkan.so.1.*

took; tests "$backend with the change"; expect 0
if [ "$system" = old ]; then
  git apply -R lab/drivers.patch && git apply lab/gl.patch && git diff --stat
  took; tests "$backend with the GL change instead"; expect 0
  exit "$bad"
fi
sudo mkdir /tmp/lavapipe && sudo mv /usr/share/vulkan/icd.d/lvp_icd* /tmp/lavapipe/
took; tests "$backend with the change, without lavapipe"; expect 0
sudo mv /tmp/lavapipe/* /usr/share/vulkan/icd.d/
git apply -R --exclude='*display_tests.rs' lab/drivers.patch && git diff --stat
took; tests "$backend without the change"
# Only the new check may fail, and without a crash.
if [ "$status" = 0 ] || grep -q "signal:" /tmp/out.txt || [ "$(grep -cE '^test .*FAILED|^test result: FAILED' /tmp/out.txt)" != 2 ] || ! grep -q "without a GPU" /tmp/out.txt; then echo "=== WRONG"; tail -60 /tmp/out.txt; bad=1; fi
exit "$bad"
