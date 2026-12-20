#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/ci/collect-parity-failure-artifacts.py"
mkdir -p "$ROOT/target"
RUN="$(mktemp -d "$ROOT/target/collect-parity-failure-artifacts-test.XXXXXX")"
cleanup() {
  find "$RUN" -mindepth 1 -delete 2>/dev/null || true
  rmdir "$RUN" 2>/dev/null || true
}
trap cleanup EXIT

ARTIFACTS="$RUN/artifacts"
mkdir -p "$ARTIFACTS/ares-cli/orca_parity/mod/fails_here" "$ARTIFACTS/ares-cli/orca_parity/mod/passes_here"
printf '{"status":"DIVERGENT"}\n' > "$ARTIFACTS/ares-cli/orca_parity/mod/fails_here/manifest.json"
printf 'small log\n' > "$ARTIFACTS/ares-cli/orca_parity/mod/fails_here/error.txt"
head -c 900 /dev/zero | tr '\0' 'g' > "$ARTIFACTS/ares-cli/orca_parity/mod/fails_here/ares.gcode"
printf 'passing case\n' > "$ARTIFACTS/ares-cli/orca_parity/mod/passes_here/manifest.json"
cat > "$RUN/junit.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<testsuites>
  <testsuite name="ares-cli::orca_parity" tests="3" failures="2">
    <testcase name="mod::passes_here" classname="ares-cli::orca_parity" time="0.1">
    </testcase>
    <testcase name="mod::fails_here" classname="ares-cli::orca_parity" time="0.1">
      <failure type="test failure">boom</failure>
    </testcase>
    <testcase name="mod::missing_dir" classname="ares-cli::orca_parity" time="0.1">
      <failure type="test failure">missing artifacts</failure>
    </testcase>
  </testsuite>
</testsuites>
EOF

python3 "$SCRIPT" \
  --junit "$RUN/junit.xml" \
  --artifacts-root "$ARTIFACTS" \
  --out "$RUN/out" \
  --max-bytes 700

test -f "$RUN/out/junit.xml"
grep -q '^ares-cli::orca_parity mod::fails_here$' "$RUN/out/failed-tests.txt"
grep -q '^ares-cli::orca_parity mod::missing_dir$' "$RUN/out/failed-tests.txt"
! grep -q 'mod::passes_here' "$RUN/out/failed-tests.txt"
test -f "$RUN/out/artifacts/ares-cli/orca_parity/mod/fails_here/manifest.json"
test -f "$RUN/out/artifacts/ares-cli/orca_parity/mod/fails_here/ares.gcode"
test ! -e "$RUN/out/artifacts/ares-cli/orca_parity/mod/passes_here/manifest.json"
total_bytes="$(find "$RUN/out/artifacts" -type f -printf '%s\n' | awk '{sum += $1} END {print sum + 0}')"
[ "$total_bytes" -le 700 ]
grep -q '^truncated-files: 1$' "$RUN/out/collection-summary.txt"
grep -q '^missing-artifact-dirs: 1$' "$RUN/out/collection-summary.txt"

mkdir -p "$RUN/bin"
cat > "$RUN/bin/taskset" <<'EOF'
#!/usr/bin/env bash
shift 2
exec "$@"
EOF
chmod +x "$RUN/bin/taskset"
mapped_root="$(PATH="$RUN/bin:$PATH" \
  ARES_PARITY_ARTIFACT_ROOT="$RUN/pin-root" \
  NEXTEST_BINARY_ID="ares-cli::orca_parity" \
  NEXTEST_TEST_NAME="mod::fails_here" \
  bash "$ROOT/scripts/ci/pin-runner.sh" bash -c 'printf "%s" "$ARES_PARITY_ARTIFACT_ROOT"')"
[ "$mapped_root" = "$RUN/pin-root/ares-cli/orca_parity/mod/fails_here" ]
test -d "$mapped_root"

python3 "$SCRIPT" \
  --junit "$RUN/missing-junit.xml" \
  --artifacts-root "$ARTIFACTS" \
  --out "$RUN/missing-out" \
  --max-bytes 700
grep -q '^junit: missing' "$RUN/missing-out/collection-summary.txt"

printf 'parity failure artifact collection checks passed\n'
