#!/usr/bin/env bash
# painter.sh ROOT FOLDER: makes a small crate with only the painter, so that it builds in seconds.
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
root=$1 crate=$2
mkdir -p "$crate/src"
# The unit tests of the painter find their font relative to its source.
ln -sfn "$root/crates/gpui" "$(dirname "$crate")/gpui"
cp "$lab/painter/main.rs" "$crate/src/"
# The versions and the compiler of the project.
cp "$root/Cargo.lock" "$root/rust-toolchain.toml" "$crate/"
cat > "$crate/Cargo.toml" <<END
[package]
name = "painter"
version = "0.0.0"
edition = "2024"

[dependencies]
anyhow = "1"
gpui_util = { path = "$root/crates/gpui_util" }
log = "0.4"
skrifa = { version = "0.50", default-features = false, features = ["std"] }
swash = "0.2.6"
tiny-skia = { version = "0.12", default-features = false, features = ["std", "simd"] }

[profile.dev]
debug = 0

[profile.dev.package."*"]
opt-level = 2

# Like a release build, but numbers that overflow and failed assertions panic.
[profile.checked]
inherits = "release"
debug-assertions = true
overflow-checks = true

[workspace]
END
python3 "$lab/patch.py" "$root/crates/gpui_renderer_wgpu/src/paint_graph.rs" "$crate/src/paint_graph.rs"
