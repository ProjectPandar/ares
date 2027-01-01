#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/ci/check-merge-group-reuse.sh"
mkdir -p "$ROOT/target"
RUN="$(mktemp -d "$ROOT/target/check-merge-group-reuse-test.XXXXXX")"
cleanup() {
  find "$RUN" -mindepth 1 -delete 2>/dev/null || true
  rmdir "$RUN" 2>/dev/null || true
}
trap cleanup EXIT

BASE=1111111111111111111111111111111111111111
HEAD=2222222222222222222222222222222222222222
TREE=3333333333333333333333333333333333333333

# A complete suite reports more JSON than Linux accepts in one argument or
# environment variable (128 KiB), so every check run carries a long summary.
write_mocks() {
  local dir="$1" parity_conclusion="$2" cancelled="${3:-}"
  mkdir -p "$dir"
  python3 - "$dir" "$parity_conclusion" "$BASE" "$HEAD" "$TREE" "$cancelled" <<'PYEOF'
import json, sys

out, parity_conclusion, base, head, tree, cancelled = sys.argv[1:]
names = [
    "fast-checks", "rust-wasm-check", "rust-clippy", "rust-cli-nonlinux-check",
    "rust-nonparity", "tier1-gate", "build-parity", "web-build", "web-streaming",
    "web-mobile", "web-packages", "web-desktop (1/4)", "parity-official (1/8)",
    "parity-seeded (1/8)",
]
runs = [
    {
        "id": i,
        "name": name,
        "status": "completed",
        "conclusion": parity_conclusion if name == "parity-seeded (1/8)" else "success",
        "output": {"summary": "x" * 16384},
    }
    for i, name in enumerate(names)
]
if cancelled:
    runs.append({"id": len(runs), "name": cancelled, "status": "completed", "conclusion": "cancelled"})
documents = {
    "pr": {
        "base": {"ref": "main", "sha": base},
        "head": {"sha": head, "repo": {"full_name": "owner/repo"}},
    },
    "commit": {"tree": {"sha": tree}},
    "checks": {"check_runs": runs},
}
for name, document in documents.items():
    with open(f"{out}/{name}.json", "w") as file:
        json.dump(document, file)
PYEOF
  [ "$(wc -c < "$dir/checks.json")" -gt 131072 ]
}

expect_reuse() {
  local dir="$1" expected="$2" actual
  actual="$(bash "$SCRIPT" --workflow tier1 --base "$BASE" --repo owner/repo \
    --ref-name "gh-readonly-queue/main/pr-7-$BASE" --head-tree "$TREE" --mock-dir "$dir")"
  diff -u <(printf '%s\n' "$expected") <(printf '%s\n' "$actual")
}

write_mocks "$RUN/passed" success
expect_reuse "$RUN/passed" "reuse_pr_checks=true
reuse_complete_suite=true
reuse_reason=pr-full-suite-passed"

write_mocks "$RUN/failed" failure
expect_reuse "$RUN/failed" "reuse_pr_checks=true
reuse_complete_suite=false
reuse_reason=pr-checks-passed"

# An earlier run of the pull request that was cancelled before its shards started.
write_mocks "$RUN/unexpanded" success 'parity-official (${{ matrix.shard }}/8)'
expect_reuse "$RUN/unexpanded" "reuse_pr_checks=true
reuse_complete_suite=true
reuse_reason=pr-full-suite-passed"

write_mocks "$RUN/cancelled" success "parity-official (2/8)"
expect_reuse "$RUN/cancelled" "reuse_pr_checks=true
reuse_complete_suite=false
reuse_reason=pr-checks-passed"
