# CLI process-stage failures do not report slicing warnings

## Upstream boundary

`OrcaSlicer.cpp:7141-7180` consumes `g_slicing_warnings` into
`sliced_info.warnings` only after `Print::process()` has returned for the
plate.  A failure thrown inside `Print::process()` (for example the wipe-tower
footprint checks at `Print.cpp:5628-5644` or compacted tower check) is caught
at `:7274-7284` before that loop, so `result.json` has `warnings: []`.  Once
`Print::process()` returned, the warnings are already in `sliced_info`; a
later failure in G-code export (`GCode::do_export` or the CLI export wrapper)
keeps them in the report.

## Ares boundary

`project_slice.rs::slice_plate_to_sink` currently copies the support-necessity
warnings into `SlicedPlate.warnings` immediately after
`support_material::check_necessity`, before `support_material::generate` and
before G-code emission.  Both `slice_plates.rs` and `direct_project.rs`
therefore see non-empty `_report.warnings` for process-stage failures and
attach them through their generic `selected_failure`/`plate_failure` paths.

The stage is tracked in core: warnings are copied to the report only after the
Print::process work (schedule, support/brim/skirt, conflict checks) has
completed and the G-code export phase begins.  Early errors that are already
marked as export-stage (`SliceError::Slicing { export_started: true }`) commit
the warnings before returning; process-stage errors leave the report warnings
empty.  No CLI list of error variants is introduced: the CLI keeps using the
report's warnings, and the stage boundary lives in the core emitter.

## Witness

`seam-gap-fill-group-key/seam20.3mf` patched with a 500 mm tower and wrapping
detection fails in the process-stage wipe-tower footprint check while its
objects produce the floating-cantilever warning; Native reports
`warnings: []`, while an export-stage failure (missing export directory with
the unmodified fixture) keeps the warning in `result.json`.  `--strict` and
`--no-check` keep the same process-stage report/exit/file shape.
