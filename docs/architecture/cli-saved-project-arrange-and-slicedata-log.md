# Saved 3MF arrange and load-slicedata conflict log parity

## Upstream behavior

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) emits two
additional diagnostic records on a saved 3MF CLI run:

- `OrcaSlicer.cpp:5943-5947` (2.5.5; 2.5.0 was 5883-5887): the selected-plate arrange path drops the prime
  tower when the plate uses at most one extruder, the run is not smooth
  timelapse, and wrapping detection is inactive or has an empty exclusion
  area. The warning at line 5946 (2.5.0: 5886) is
  `runarrange: not a multi-color object anymore, drop the wipe tower before arrange.`
  It is emitted whenever that arrange path runs, including `--arrange 1` and
  active `--repetitions`.
- `OrcaSlicer.cpp:6365-6374` (2.5.5; 2.5.0 was 6308-6317): in the action loop, `--load-slicedata` rejects an
  existing `--export-slicedata` with
  `should not set load_slicedata and export_slicedata together.` (line 6367; 2.5.0: 6310),
  or active repetitions (`duplicate_count > 0`) with
  `should not set load_slicedata when set repetitions.` (line 6373; 2.5.0: 6316). Both log
  at error level, record `CLI_INVALID_PARAMS` (`-2`, exit 254), and run after
  any earlier slice action has completed.

The arrange record is warning level (`--debug >= 2`). The load-slicedata
conflict record is error level and appears at the default verbosity and with
`--logfile`; `--debug 0` suppresses both.

## Rust boundary

`crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs` already decides
whether the selected plate drops its tower. It returns the typed
`SavedProjectDiagnostic::ArrangeDropWipeTower` event through the existing
project pending-event channel.

`crates/ares-core/src/slicer_context/diagnostics.rs` adds the saved-project
diagnostic callback to `SlicerContext`. `crates/ares-core/src/project_slice/`
flushes the pending saved-project load group before arrange, then the arrange
event after `placement::arrange` and after `arrange_profile_loaded`, before
slicing. The CLI registers the callback in
`direct_project.rs` and `slice_plates/options.rs` so `DiagnosticLog` renders
it in the existing sink.

`crates/ares-cli/src/dispatch.rs` writes the upstream load-slicedata conflict
records through `DiagnosticLog::error` before returning the existing invalid
parameter failure. Exit code, stderr, stdout, report data and published
artifacts remain unchanged.

## Included and deferred

Included: selected saved 3MF arrange (`--arrange 1`, repetitions), the
`--slice 1 --repetitions 2 --load-slicedata` conflict at default and warning
verbosity, `--logfile` redirection, `--debug 0` suppression, and exact ordered
log bytes on both lanes.

Deferred: all-plates global arrange tower messages other than the selected
plate path; arrange retry diagnostics other than `ArrangeCannotFit`; export-slicedata/load-slicedata
conflict routes outside the CLI action loop; `--debug 3..5` traces.
