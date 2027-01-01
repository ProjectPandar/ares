# CI and GitHub Merge Queue Operations

This document describes how Ares runs continuous integration on public
`ubuntu-latest` GitHub-hosted runners with GitHub Merge Queue, diff-based PR
selection, strict latency budgets, and versioned GHCR container images.

## Workflow Layout

| Workflow | Triggers | Purpose |
|---|---|---|
| `.github/workflows/tier1.yml` | `pull_request`, `merge_group` (`checks_requested`) | Runs `fast-checks` (merged small checks + strict ms budgets) alongside parallel `rust-wasm-check`, `rust-clippy`, and `rust-nonparity` on PRs using diff selection (`scripts/ci/select-pr-checks.sh`). On `merge_group`, `scripts/ci/check-merge-group-reuse.sh` verifies fail-closed whether the single-PR queue commit has an identical `base_sha` and `HEAD^{tree}` to a same-repo PR head whose checks already passed, skipping duplicate PR jobs (and full-suite shards if `run-full-parity` already passed on that tree); otherwise runs the full suite (8 `parity-official` + 8 `parity-seeded` + 4 timing-balanced `web-desktop` shards + `web-streaming` + `web-packages` + `web-mobile` on the prebuilt `ci-toolchain:browsers-*` container) unless every changed file is strictly a pure Markdown doc (`docs/**/*.md`, `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `CHANGELOG.md`). Does not re-run on `push: main`. |
| `.github/workflows/cloudflare-pages.yml` | `pull_request`, `merge_group`, `push: main` | On `pull_request`, `pages-build` builds, checks, and runs Playwright `test:pages` (skipping in ~8s when web/WASM are untouched). On `merge_group`, skips in ~8s on docs-only diffs or when `scripts/ci/check-merge-group-reuse.sh` verifies `pages-build` already passed on the exact same `base_sha` and `HEAD^{tree}`. On `push: main`, `pages-build` only builds and packages `web/app/dist` (skipping tests already gated by `merge_group`) and `deploy` publishes directly to Cloudflare Pages (~24s). |
| `.github/workflows/oracles-build.yml` | `workflow_dispatch`, `push: main` on oracle recipe/patch paths | Builds only the programs of `scripts/ci/oracles.tsv` whose Nix store path the pinned image does not hold, takes all others from that image, stages the deduplicated runtime closure + preset catalog into `ghcr.io/<owner>/<repo>/ci-oracles:<tag>`, and retains the latest 3 versions. |
| `.github/workflows/toolchain-build.yml` | `workflow_dispatch`, `push: main` on `scripts/ci/toolchain-image.*` or `ci-toolchain.Dockerfile` | Builds and publishes SHA-256-verified `ghcr.io/<owner>/<repo>/ci-toolchain:base-<hash>` and `browsers-<hash>` images (Rust `1.99.0`, `cargo-nextest`, `wasm-bindgen`, pinned Bun canary, `hk`, Playwright). |

The oracle image includes the source-pinned `cut-plane` observer used by the web Cut and Dovetail cases. The web shard restore exports its verified executable as `ARES_ORCA_CUT_PLANE_BIN`.

## Non-Negotiable Rules & Latency Budgets

1. **Complete suite before `main`**: `merge_group` always runs 100% of native, parity, and web E2E tests unconditionally. Diff selection (`scripts/ci/select-pr-checks.sh`) narrows PR feedback only.
2. **Never hide failures**: zero retries (`--retries 0`), no relaxed timeouts, no skipped flaky tests.
3. **Never reduce checks**: lint rules (`web/.oxlintrc.json`), formatters (`bun fmt`, `cargo fmt`), TS7 `bun check`, unit tests (`bun test --randomize`), and required status checks only stay or grow.
4. **Enforced budgets** (`scripts/ci/run-fast-checks.sh` fails any check exceeding its budget):
   - PR wait: `< 5s` (`cancel-in-progress: true` on `pull_request`)
   - `bun fmt --check`: `<= 1,000ms` (measured `~31ms`)
   - `bun --cwd web lint --no-script --max-warnings=0 packages app e2e pages`: `<= 1,000ms` (measured `~172ms`)
   - `bun check` (TypeScript 7): `<= 5,000ms` (measured `~1,540ms` incl. `.d.ts` + profile build)
   - `bun test --randomize`: `<= 5,000ms` (measured `~600ms`)
   - Local `hk` hooks (`hk.pkl`): `< 9s`

## Diff-Based PR Selection & Full-Rerun Triggers

`scripts/ci/select-pr-checks.sh` runs locally inside each parallel PR job (zero serial `plan` job wait). Touching any of the following **full-rerun triggers** forces every PR check to run:

- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.config/nextest.toml`, `.cargo/*`, `vendor/*`
- `web/package.json`, `web/bun.lock`, `web/tsconfig*.json`, `web/.oxlintrc.json`, `web/bunfig.toml`, `web/packages/ares-wasm-js/scripts/build-wasm.mjs`
- `.github/workflows/tier1.yml`, `.github/workflows/cloudflare-pages.yml`, `.github/actions/*`
- `scripts/ci/*`, `scripts/gen-configdef*`, `scripts/verify-configdef.mjs`
- Any uncategorized path (fail-closed default).

## Shard Balancing & Completeness Proofs

- **Web E2E (`scripts/ci/balance-web-shards.mjs`)**: `web-build` restores one timing set once, computes a single LPT plan over the discovered `web-desktop` specs, proves the four shards are disjoint and complete, and uploads the four shard lists as the `web-desktop-plan` artifact. Each `web-desktop` shard runs its assigned list with `--workers 1 --retries 0`. `web-desktop-coverage` reads the four Playwright JSON reports and fails unless the union of executed specs equals 100% of the discovered desktop spec set with zero duplicates. `fast-checks` and `pre-push` run `verify` to prove the planner itself partitions any input spec set completely.
- **Parity (`scripts/ci/verify-parity-shards.sh`)**: proves in `build-parity` that the 8 `parity-official` and 8 `parity-seeded` `nextest` hash shards are disjoint and cover 100% of each profile's tests. Hash partitions depend only on the immutable archive and test names, not on restored cache state, so shards cannot diverge the way timing-based web shards could.

## Failure Artifacts

A failing Tier 1 test job uploads short-lived diagnostics so a failed shard can be
inspected without rerunning it:

- `web-desktop-report-<shard>` (14 days): Playwright JSON report
  `desktop-<shard>.json`, uploaded on success and failure so `web-desktop-coverage`
  always checks every shard report; a missing report fails that job.
- `web-desktop-failure-<shard>` (7 days, failure only): the JSON report and
  `desktop-<shard>/` test-results (traces and screenshots for failed tests;
  passing tests' output is discarded).
- `web-streaming-failure`, `web-packages-failure`, `web-mobile-failure` (7 days,
  failure only): Playwright JSON report and test-results directory.
- `parity-official-failure-<shard>` and `parity-seeded-failure-<shard>` (7 days,
  failure only): nextest `junit.xml`, `failed-tests.txt`, `collection-summary.txt`,
  and `artifacts/<binary>/<test>/` for failed tests only, collected by
  `bun scripts/ci/collect-parity-failure-artifacts.mjs`. Each test gets an isolated
  artifact root, which `scripts/ci/pin-runner.sh` removes as soon as the test passes;
  the copied payload is capped at 100 MiB per shard and files that cross the cap are
  truncated and recorded in `collection-summary.txt`.
- `rust-nonparity-junit` and `rust-nonparity-artifacts` (7 days, failure only):
  nextest `junit.xml` with failed-test output plus the `enum.*` and
  `configdef-context.*` artifact directories.

Playwright keeps traces and screenshots only for failed tests (`trace:
retain-on-failure`, `screenshot: only-on-failure`, `preserveOutput:
failures-only`); tests still run with zero retries. On a full 99-test desktop
shard with workers=1, enabling `retain-on-failure` changed wall time from 804,889
ms to 840,363 ms (+4.4%) with identical per-test outcomes; the failed test left a
4.7 MiB `trace.zip`, the shard JSON report was about 144 KiB, and with
`preserveOutput: failures-only` its captured output directory was 4.46 MB. A
parity failure payload is typically a few MiB, bounded by the 100 MiB cap.

## Local Hooks (`hk`)

Install the enforced git hooks (`hk v2.14.0`):

```bash
hk install
hk validate
hk run pre-push
```

- `pre-commit`: runs `rustfmt --check`, `bun fmt --check`, staged-file `bun --cwd web lint --no-script --max-warnings=0`, and `bash -n` (`< 1s`).
- `pre-push`: runs `cargo fmt --check`, `web fmt:check`, `web lint`, `balance-web-shards.mjs verify` with its script behavior test, and `scripts/ci` checks (`< 9s`).

## One-Time GitHub Repository Setup

1. Ensure `ghcr.io/<owner>/<repo>/ci-oracles` and `ci-toolchain` packages have **Public** visibility in GitHub Packages settings for fork PRs.
2. Under **Settings -> Rules -> Rulesets** targeting `main`, enable:
   - `Require linear history`
   - `Require pull request before merging`
   - `Require status checks to pass before merging` with ONLY the two stable checks: `tier1-gate` and `pages-build`
   - `Require merge queue` (Rebase/Squash, build concurrency `1` on the 20-job public tier, min `1`, max `3`, timeout `90m`).
     With Rebase, GitHub takes at most 100 commits per pull request and removes a longer one from the queue as `merge_conflict`
     (`rebaseable: false` in `gh api repos/<owner>/<repo>/pulls/<number>`). `fast-checks` fails above 100 commits.
