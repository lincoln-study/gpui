#!/usr/bin/env bash
# Fetches the program of an earlier run, if lab/from.txt names one, and the Cargo state if a library is missing.
set -uo pipefail
arch=$1 app=no
run=$(awk -v arch="$arch" '$1 == arch { print $2 }' lab/from.txt)
fetch() { gh run download "$run" -R "$GITHUB_REPOSITORY" -n "$1-$arch" -D old && tar xf "old/$1.tar" && rm -rf old; }
if [[ -n "${run:-}" ]]; then
  fetch app && app=yes
fi
[[ -d app/dll/base ]] && mv app/dll/base app/dll/1b927f608af5
missing=0
mkdir -p app/dll && : > app/dll/variants.txt
while read -r name sha more; do
  [[ -z "$name" || "$name" == "#"* ]] && continue
  echo "$name ${sha:0:12} $more" >> app/dll/variants.txt
  [[ -f "app/dll/${sha:0:12}/loom_gpui.dll" ]] || missing=$((missing + 1))
done < lab/variants.txt
[[ $missing != 0 && $app == yes ]] && { fetch state || echo "no state"; }
echo "app=$app" >> "$GITHUB_OUTPUT"
echo "missing=$missing" >> "$GITHUB_OUTPUT"
echo "app=$app missing=$missing"
cat app/dll/variants.txt
