#!/usr/bin/env bash
set -euo pipefail
exec "$ARES_RUNNER_CLANG" -mno-bulk-memory -mno-bulk-memory-opt \
    "-ffile-prefix-map=${OUT_DIR:-/quickjs}=/quickjs" "$@"
