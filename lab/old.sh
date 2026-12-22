#!/usr/bin/env bash
# Fetches the program and the Cargo state of an earlier run, if lab/from.txt names one.
set -uo pipefail
arch=$1 app=no state=no
read -r run < lab/from.txt || true
if [[ -n "${run:-}" ]]; then
  gh run download "$run" -R "$GITHUB_REPOSITORY" -n "app-$arch" -D old && tar xf old/app.tar && rm -rf old && app=yes
  gh run download "$run" -R "$GITHUB_REPOSITORY" -n "state-$arch" -D old && tar xf old/state.tar && rm -rf old && state=yes
fi
echo "app=$app" >> "$GITHUB_OUTPUT"
echo "state=$state" >> "$GITHUB_OUTPUT"
echo "app=$app state=$state"
