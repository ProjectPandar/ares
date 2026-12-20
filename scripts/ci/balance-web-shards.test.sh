#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/ci/balance-web-shards.mjs"
mkdir -p "$ROOT/target"
RUN="$(mktemp -d "$ROOT/target/balance-web-shards-test.XXXXXX")"
cleanup() {
  find "$RUN" -mindepth 1 -delete 2>/dev/null || true
  rmdir "$RUN" 2>/dev/null || true
}
trap cleanup EXIT

WEB="$RUN/web"
mkdir -p "$WEB/e2e"
cat > "$WEB/playwright.config.ts" <<'EOF'
export default {
  testDir: "e2e",
  projects: [{ name: "desktop" }],
};
EOF
specs=(alpha beta gamma delta epsilon zeta eta theta)
for name in "${specs[@]}"; do
  : > "$WEB/e2e/${name}.spec.ts"
  printf '%s.spec.ts\n' "$name"
done | sort > "$RUN/expected.txt"

cat > "$RUN/make-report.mjs" <<'EOF'
import { readFileSync, writeFileSync } from "node:fs";

const [listFile, outFile] = process.argv.slice(2);
const files = readFileSync(listFile, "utf8")
  .split("\n")
  .map((line) => line.trim())
  .filter(Boolean);
const suites = files.map((file) => ({
  title: file,
  file: `e2e/${file}`,
  specs: [
    {
      title: file,
      file: `e2e/${file}`,
      tests: [{ results: [{ status: "passed", duration: 10 }] }],
    },
  ],
}));
writeFileSync(outFile, `${JSON.stringify({ suites })}\n`);
EOF

plan_check() {
  local timings="$1" out_dir="$2"
  bun "$SCRIPT" plan --web-dir "$WEB" --project desktop --total 4 \
    --timings "$timings" --out-dir "$out_dir" > "$out_dir.log"
  local i
  for i in 1 2 3 4; do
    test -f "$out_dir/shard-$i.txt"
  done
  cat "$out_dir"/shard-*.txt | sed '/^$/d' | sort > "$out_dir.union"
  diff -u "$RUN/expected.txt" "$out_dir.union"
  [ "$(cat "$out_dir"/shard-*.txt | grep -c .)" -eq 8 ]
  [ "$(sort -u "$out_dir.union" | grep -c .)" -eq 8 ]
}

mkdir -p "$RUN/timings-empty" "$RUN/timings-skewed"
cat > "$RUN/timings-skewed/shard-1.json" <<'EOF'
{"alpha.spec.ts":100000,"beta.spec.ts":1000,"gamma.spec.ts":1000,"delta.spec.ts":1000,"epsilon.spec.ts":1000,"zeta.spec.ts":1000,"eta.spec.ts":1000,"theta.spec.ts":1000}
EOF
plan_check "$RUN/timings-empty" "$RUN/plan-default"
plan_check "$RUN/timings-skewed" "$RUN/plan"
if diff -q "$RUN/plan-default" "$RUN/plan" >/dev/null 2>&1; then
  echo "plan ignored recorded timings" >&2
  exit 1
fi

mkdir -p "$RUN/reports-complete"
for i in 1 2 3 4; do
  bun "$RUN/make-report.mjs" "$RUN/plan/shard-$i.txt" "$RUN/reports-complete/desktop-$i.json"
done
bun "$SCRIPT" verify-reports --web-dir "$WEB" --project desktop --total 4 \
  --reports-dir "$RUN/reports-complete" > "$RUN/verify-complete.log"
grep -q 'coverage PROVEN: 8 specs' "$RUN/verify-complete.log"

mkdir -p "$RUN/reports-missing"
cp -a "$RUN/reports-complete/." "$RUN/reports-missing/"
for i in 1 2 3 4; do
  if [ "$(grep -c . "$RUN/plan/shard-$i.txt")" -ge 2 ]; then
    tail -n +2 "$RUN/plan/shard-$i.txt" > "$RUN/missing-list.txt"
    bun "$RUN/make-report.mjs" "$RUN/missing-list.txt" "$RUN/reports-missing/desktop-$i.json"
    break
  fi
done
if bun "$SCRIPT" verify-reports --web-dir "$WEB" --project desktop --total 4 \
  --reports-dir "$RUN/reports-missing" > "$RUN/verify-missing.log" 2>&1; then
  echo "missing spec report was accepted" >&2
  exit 1
fi
grep -q 'missing=' "$RUN/verify-missing.log"

mkdir -p "$RUN/reports-absent"
cp -a "$RUN/reports-complete/." "$RUN/reports-absent/"
rm "$RUN/reports-absent/desktop-4.json"
if bun "$SCRIPT" verify-reports --web-dir "$WEB" --project desktop --total 4 \
  --reports-dir "$RUN/reports-absent" > "$RUN/verify-absent.log" 2>&1; then
  echo "missing shard report was accepted" >&2
  exit 1
fi
grep -q 'missing report for shard 4/4' "$RUN/verify-absent.log"

mkdir -p "$RUN/reports-duplicate"
cp -a "$RUN/reports-complete/." "$RUN/reports-duplicate/"
cat "$RUN/plan/shard-1.txt" "$RUN/plan/shard-2.txt" | sed '/^$/d' | sort > "$RUN/duplicate-list.txt"
bun "$RUN/make-report.mjs" "$RUN/duplicate-list.txt" "$RUN/reports-duplicate/desktop-2.json"
if bun "$SCRIPT" verify-reports --web-dir "$WEB" --project desktop --total 4 \
  --reports-dir "$RUN/reports-duplicate" > "$RUN/verify-duplicate.log" 2>&1; then
  echo "duplicate spec report was accepted" >&2
  exit 1
fi
grep -q 'executed in shards' "$RUN/verify-duplicate.log"

mkdir -p "$RUN/div-1" "$RUN/div-2" "$RUN/div-3" "$RUN/div-4" "$RUN/reports-divergent"
cat > "$RUN/div-2/timings.json" <<'EOF'
{"alpha.spec.ts":100000}
EOF
cat > "$RUN/div-3/timings.json" <<'EOF'
{"beta.spec.ts":100000}
EOF
cat > "$RUN/div-4/timings.json" <<'EOF'
{"gamma.spec.ts":100000,"delta.spec.ts":50000}
EOF
for i in 1 2 3 4; do
  bun "$SCRIPT" select --web-dir "$WEB" --project desktop --shard "$i" --total 4 \
    --timings "$RUN/div-$i" > "$RUN/div-list-$i.txt"
  bun "$RUN/make-report.mjs" "$RUN/div-list-$i.txt" "$RUN/reports-divergent/desktop-$i.json"
done
if bun "$SCRIPT" verify-reports --web-dir "$WEB" --project desktop --total 4 \
  --reports-dir "$RUN/reports-divergent" > "$RUN/verify-divergent.log" 2>&1; then
  echo "divergent timing reports were accepted" >&2
  exit 1
fi
grep -q 'Shard coverage violation' "$RUN/verify-divergent.log"

printf 'balance-web-shards behavior checks passed\n'
