#!/usr/bin/env bash
# Runs the lines of spec.txt that belong to one group. A line is
# GROUP|CHECK|BRANCH|pass or fail|shell command that changes the tree first.
set -uo pipefail
group=$1
lab=$(cd "$(dirname "$0")" && pwd)
export base lab
bad=0

run() {
    case "$check" in
        style)
            # Some files of the untouched branch aren't formatted, so look only at ours.
            cargo fmt --all -- --check | sed "s#$PWD/##" > /tmp/fmt.txt
            files=$(git diff --name-only --diff-filter=d "$base" HEAD)
            for file in $files; do
                echo "SUMMARY changed $file"
                if grep -q "^Diff in $file:" /tmp/fmt.txt; then
                    awk -v file="Diff in $file:" '/^Diff in /{p = index($0, file)} p' /tmp/fmt.txt
                    return 1
                fi
            done
            ./script/check-todos && node script/release-notes check && /tmp/typos --config ./.config/typos.toml $(grep -v "\.ttf$" <<< "$files")
            ;;
        lint*) cargo clippy --locked -p gpui_platform_linux --release --all-targets --all-features -- --deny warnings ;;
        clippy-tests) cargo clippy --locked -p gpui_platform --release --all-targets --all-features -- --deny warnings ;;
        unit) cargo test --locked -p gpui_platform_linux ;;
        wgpu) cargo test --locked -p gpui_renderer_wgpu && cargo test --locked -p gpui_platform --test text_system ;;
        clippy-wgpu) cargo clippy --locked -p gpui_renderer_wgpu --release --all-targets --all-features -- --deny warnings ;;
        fonts)
            mkdir -p crates/gpui_renderer_wgpu/examples
            cp "$lab/emoji_fonts.rs" crates/gpui_renderer_wgpu/examples/
            cargo run --locked -p gpui_renderer_wgpu --example emoji_fonts
            ;;
        bench)
            cp "$lab/layout_line.rs" crates/gpui_renderer_wgpu/benches/
            [[ -n $change ]] && baseline=--save-baseline || baseline=--baseline
            cargo bench --locked -p gpui_renderer_wgpu --bench layout_line -- --noplot --warm-up-time 1 --measurement-time 4 $baseline before |
                sed 's/^/SUMMARY /'
            ;;
        x11*) bash .github/scripts/linux-window-tests.sh x11 ;;
        wayland*) bash .github/scripts/linux-window-tests.sh wayland ;;
        notify) bash "$lab/notify.sh" ;;
        clipboard) bash "$lab/clipboard.sh" ;;
        colrlab) bash "$lab/colr/lab.sh" ;;
        colrfuzz) bash "$lab/colr/fuzz.sh" ;;
        colrmutate) python3 "$lab/colr/mutate.py" ;;
        wasm)
            rustup target add wasm32-unknown-unknown &&
                cargo check --locked -p gpui_platform_web --no-default-features --target wasm32-unknown-unknown ;;
    esac
}

if grep -q "^$group|style" "$lab/spec.txt"; then
    curl -sL https://github.com/crate-ci/typos/releases/download/v1.40.0/typos-v1.40.0-x86_64-unknown-linux-musl.tar.gz | tar xz -C /tmp ./typos
fi
while IFS='|' read -r line_group check branch expect change; do
    [[ $line_group == "$group" ]] || continue
    git checkout -q -f "origin/$branch" && git clean -fdq -e target
    base=$(git merge-base upstream/telegram HEAD)
    echo "== $check: $branch ($(git rev-parse --short HEAD)) ${change:+with: $change}"
    if [[ -n $change ]]; then
        eval "$change" || exit 1
        git status --short
    fi
    echo "::group::log"
    # A failing Wayland test can crash while it unwinds, before the harness prints its output.
    [[ $expect == fail ]] && export RUST_TEST_NOCAPTURE=1 || unset RUST_TEST_NOCAPTURE
    run > /tmp/log.txt 2>&1
    status=$?
    cat /tmp/log.txt
    echo "::endgroup::"
    result=pass
    (( status == 0 )) || result=fail
    # A build that breaks proves nothing about the test.
    grep -q "could not compile" /tmp/log.txt && result=broken
    grep -E "^test result|^     Running|^SUMMARY" /tmp/log.txt | tail -120
    if [[ $result != pass ]]; then
        grep -E "^(error|warning: unused)|panicked at|^Diff in" -A16 /tmp/log.txt | head -90
    fi
    echo "RESULT $check $branch${change:+ [$change]}: $result, expected $expect"
    [[ $result == "$expect" ]] || bad=1
done < <(grep -v '^#' "$lab/spec.txt")
exit $bad
