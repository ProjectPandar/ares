#!/usr/bin/env bash
set -euo pipefail

# Run non-parity workspace tests for the selected crates (or all workspace crates
# when RUST_CRATES=all). The parity shards run the test binaries that need OrcaSlicer.

RUST_CRATES="${RUST_CRATES:-all}"
TMP_ROOT="${RUNNER_TEMP:-/tmp}"

context_artifacts="$(mktemp -d "${TMP_ROOT}/configdef-context.XXXXXXXX")"
enum_artifacts="$(mktemp -d "${TMP_ROOT}/enum.XXXXXXXX")"
export ARES_CONFIGDEF_CONTEXT_ARTIFACTS="$context_artifacts"
export ARES_ENUM_ARTIFACTS="$enum_artifacts"

python3 - "$RUST_CRATES" <<'PYEOF'
import json, subprocess, sys
selected = sys.argv[1]
want = None if selected == "all" else set(selected.split())
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--no-deps", "--format-version", "1"], text=True))
pkgs = []
include_cli = False
has_lib = False
has_bin = False
tests = []
seen_tests = set()
for pkg in meta["packages"]:
    name = pkg["name"]
    if want is not None and name not in want:
        continue
    pkgs.extend(["-p", name])
    if name == "ares-cli":
        include_cli = True
    for target in pkg["targets"]:
        kinds = set(target["kind"])
        if kinds & {"lib", "rlib", "cdylib", "proc-macro"}:
            has_lib = True
        if "bin" in kinds:
            has_bin = True
        if "test" in kinds and target["name"] not in {"orca_parity", "damaged_projects"}:
            if target["name"] not in seen_tests:
                seen_tests.add(target["name"])
                tests.extend(["--test", target["name"]])
if pkgs:
    args = ["cargo", "nextest", "run", "--no-fail-fast", *pkgs]
    if include_cli:
        if has_lib:
            args.append("--lib")
        if has_bin:
            args.append("--bins")
        args.extend(tests)
    if not include_cli or has_lib or has_bin or tests:
        subprocess.check_call(args)
PYEOF

# The standalone samples are outside the workspace; isolate their target dir so
# [profile.dev] plugin builds do not thrash or bloat the main workspace cache.
rustup component add rustfmt clippy
(
    export CARGO_TARGET_DIR="$PWD/target/plugin-samples"
    for sample in staggered-perimeters subdivided-outer-walls rust-starter; do
        manifest="plugins/$sample/Cargo.toml"
        cargo fmt --manifest-path "$manifest" --check
        cargo clippy --manifest-path "$manifest" --locked --all-targets -- -D warnings
        cargo nextest run --manifest-path "$manifest" --locked
    done
)
