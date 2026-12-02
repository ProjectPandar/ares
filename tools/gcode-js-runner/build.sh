#!/usr/bin/env bash
set -euo pipefail
runner_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
cd -- "$runner_dir"
: "${ARES_RUNNER_CLANG:?set to the path to Clang 21.1.8}"
: "${1:?pass the output asset path}"
export CC_wasm32_unknown_unknown="$runner_dir/clang.sh"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$runner_dir/target}"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f-Ctarget-feature=-bulk-memory,-bulk-memory-opt'
cargo build --locked --release --target wasm32-unknown-unknown
cp -- "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/ares_gcode_js_runner.wasm" "$1"
chmod 644 -- "$1"
