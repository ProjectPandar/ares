#!/usr/bin/env bash
# nextest target runner: pins each test process (and the Orca it spawns) to one
# CPU, so available_parallelism() is 1 for both Ares and Orca, while different
# tests run on different CPUs. Used as
# CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER in parity jobs. It also isolates
# each test's parity artifact root by binary id and test name. Only failed tests'
# artifacts are collected; a passed test's directory is removed at once, because
# many hold a copy of the debug `ares` binary and together they fill the disk.
n=$(nproc --all)
cpu=$(( (${ARES_PIN_OFFSET:-0} + ${NEXTEST_TEST_GLOBAL_SLOT:-0}) % n ))
# Seeded reports record the replay CPU; it is the one this test is pinned to.
export ORCA_REPLAY_CPU=$cpu
if [ -n "${ARES_PARITY_ARTIFACT_ROOT:-}" ] && [ -n "${NEXTEST_BINARY_ID:-}" ] && [ -n "${NEXTEST_TEST_NAME:-}" ]; then
  binary_rel="${NEXTEST_BINARY_ID//::/\/}"
  # Flat, so that a test sharing its name with a module never contains another test.
  test_rel="${NEXTEST_TEST_NAME//::/--}"
  isolated="${ARES_PARITY_ARTIFACT_ROOT%/}/$binary_rel/$test_rel"
  mkdir -p "$isolated" && export ARES_PARITY_ARTIFACT_ROOT="$isolated"
fi
taskset -c "$cpu" "$@" || exit
[ -z "${isolated:-}" ] || rm -rf "$isolated"
