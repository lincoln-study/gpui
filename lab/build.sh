#!/usr/bin/env bash
# Builds LoomDesktop once, then loom_gpui.dll for every line of lab/variants.txt.
set -euo pipefail
arch=$1
top=$(pwd) here=$(cygpath -m "$PWD")
read -r loom < lab/loom.txt
fetch() { # folder url sha
  [[ -d "$1/.git" ]] || git init -q "$1"
  git -C "$1" fetch -q --depth 1 "$2" "$3"
  git -C "$1" checkout -q -f FETCH_HEAD
}
command -v python3 || { mkdir -p shim; printf '#!/bin/sh\nexec python "$@"\n' > shim/python3; chmod +x shim/python3; export PATH="$PWD/shim:$PATH"; }
python3 --version; rustup --version; rustc -vV || true
fetch Loom https://github.com/TelegramMessenger/Loom.git "$loom"
mapfile -t variants < <(grep -v '^#' lab/variants.txt)
read -r _ first _ <<< "${variants[0]}"
source_of() { gh api "repos/TelegramMessenger/gpui/commits/$1" --jq .sha > /dev/null 2>&1 && echo https://github.com/TelegramMessenger/gpui.git || echo https://github.com/lincoln-study/gpui.git; }
fetch gpui "$(source_of "$first")" "$first"
printf '\n[patch."https://github.com/TelegramMessenger/gpui"]\ngpui = { path = "%s/gpui/crates/gpui" }\ngpui_platform = { path = "%s/gpui/crates/gpui_platform" }\n' "$here" "$here" >> Loom/Devkit/gpui/Cargo.toml
[[ -f state/Cargo.lock ]] && cp state/Cargo.lock Loom/Devkit/gpui/Cargo.lock
sed -i 's/ --locked / /' Loom/Devkit/desktop/package.sh
sed -i 's|cp "$(cygpath -u "$SYSTEMROOT")/System32/$file" "$out/"|cp "$(cygpath -u "$SYSTEMROOT")/System32/$file" "$out/" \|\| true|' Loom/Devkit/desktop/package.sh
export CARGO_TARGET_DIR="$here/target"
mkdir -p app/dll
if [[ ! -f app/LoomDesktop/LoomDesktop.exe ]]; then
  (cd Loom/Devkit/desktop && time ./package.sh)
  cp -R Loom/Devkit/desktop/dist/LoomDesktop app/
  rm -f app/LoomDesktop/loom_gpui.dll
fi
[[ -d app/dll/base ]] && mv app/dll/base app/dll/1b927f608af5
: > app/dll/variants.txt
for line in "${variants[@]}"; do
  read -r name sha more <<< "$line"
  place="app/dll/${sha:0:12}"
  if [[ ! -f "$place/loom_gpui.dll" ]]; then
    git -C gpui fetch -q --depth 1 "$(source_of "$sha")" "$sha"
    git -C gpui checkout -q -f FETCH_HEAD
    (cd Loom/Devkit/gpui && time cargo rustc --release --lib --crate-type cdylib --features capture)
    mkdir -p "$place"
    cp target/release/loom_gpui.dll target/release/loom_gpui.pdb "$place/"
  fi
  echo "$name ${sha:0:12} $more" >> app/dll/variants.txt
  sha256sum "$place/loom_gpui.dll"
done
cat app/dll/variants.txt
du -sh app target "$HOME/.cargo/registry" 2>/dev/null || true
tar cf app.tar app
mkdir -p state && cp Loom/Devkit/gpui/Cargo.lock state/
rm -rf target/release/incremental
tar cf state.tar state target
