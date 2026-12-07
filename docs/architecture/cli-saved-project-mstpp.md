# Saved-project per-plate slicing time limit

Port OrcaSlicer v2.5.0's `mstpp` action to the Ares saved-project CLI route. The upstream reference is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

`libslic3r/Config.cpp:1865-1869` records each first-seen CLI option in parse order. `OrcaSlicer.cpp:8222-8226` converts that ordered list into actions, and `OrcaSlicer.cpp:6396-6397` applies the `mstpp` scalar when its action is reached. The action therefore has the same ordering semantics as the existing saved-project `--slice` route: a limit before the selector is available to the slice, while a limit after the selector does not constrain that slice.

`OrcaSlicer.cpp:7263-7271` samples whole-second wall-clock time after each plate's G-code export, compares it with the nonzero limit, records the failed plate, writes the diagnostic, and exits. `record_exit_reson` at `OrcaSlicer.cpp:535-575` writes the Linux `result.json` fields used by scripted callers.

The Rust destination is `crates/ares-cli/src/direct_project.rs`, using the ordered action state produced by `crates/ares-cli/src/args.rs` and the shared wall-clock/post-export behavior introduced for direct STL slicing in `crates/ares-cli/src/direct_stl/time_limit.rs`.

## Included behavior

- Accept `--mstpp` with a positional saved Orca/BBL 3MF for `--slice 0` (all plates) and `--slice N` (one-based selected plate).
- Treat zero as unlimited. For a nonzero limit, start a whole-second wall-clock sample before each saved plate and check it after that plate's G-code export.
- Preserve Native action order: a limit before `--slice` applies to the saved slice; a limit placed after `--slice` is cleared for that action and behaves like omission.
- On an exceeded limit, retain the already-exported plate output and report the one-based plate, return code, elapsed time, limit, and warning through the existing Ares failure and `result.json` paths. Do not use a fixed positive duration in parity tests.
- Keep the direct-STL-only admission rule for the direct-STL route separate from the saved-project route.

## Deferred behavior

This slice does not change direct STL timing semantics, multi-input STL timing, export-only actions, or non-slice subcommands. It does not add a watchdog or a monotonic-time replacement for OrcaSlicer's whole-second wall-clock comparison. Timing-sensitive positive-limit failures remain runtime behavior rather than fixed-duration test assertions; parity coverage uses omission, a generous limit, and action-order controls with complete Native/Ares output comparisons.
