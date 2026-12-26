# CLI `--debug 2` Startup Version Diagnostic Parity

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1524-1538`: after configuring CLI logging (`--debug`, `--logfile`) and before loading inputs or dispatching actions, OrcaSlicer logs `cli mode, Current OrcaSlicer Version 2.5.0` at `warning` severity (`--debug >= 2`).
- At `--debug 0` and `--debug 1` (the default), this warning is suppressed and does not create `00000.log`.
- `--help`-only invocations exit earlier (`OrcaSlicer.cpp:1280`) before startup version logging.

## Rust Destination Boundary

- `crates/ares-cli/src/diagnostics.rs`: make `DiagnosticLog::startup_version()` idempotent via an internal `startup_version_logged: bool` flag so combo CLI invocations (`--info --export-stl`, `--info --export-3mf`, `--info --export-settings`, or saved-3MF `--export-stl`) emit the startup version line at most once per invocation.
- `crates/ares-cli/src/cli_info.rs`, `crates/ares-cli/src/mesh_inspect.rs`, `crates/ares-cli/src/paint_inspect.rs`, `crates/ares-cli/src/export_stl/routes.rs`, `crates/ares-cli/src/strict_only.rs`: call `args.diagnostics.startup_version()` on non-slice action routes alongside the existing calls in `direct_stl.rs`, `export_3mf.rs`, and `direct_stl/export_settings.rs`.

## Included vs Deferred Behavior

- **Included**:
  - `--debug 2` warning-level `cli mode, Current OrcaSlicer Version 2.5.0` emission in `00000.log` (or `--logfile`) across `--info`, `--inspect-mesh`, `--inspect-paint`, `--export-stl`, `--export-stls`, `--export-3mf`, `--check-config-only`, and combo action invocations (emitted once, never duplicated, and never emitted at `--debug 0` or `--debug 1`).
- **Deferred**:
  - Mirroring internal C++ `BOOST_LOG_TRIVIAL(info|debug|trace)` developer trace lines at `--debug 3..5` (C++-internal file/line/address traces that are not part of the CLI user-observable contract).

## Temporary Compatibility Shell Replacement

Extends the existing `DiagnosticLog::startup_version()` hook from slice/export-3mf/export-settings routes to all remaining non-slice CLI action routes so `--debug 2` behavior matches `OrcaSlicer.cpp:1524-1538` uniformly.
