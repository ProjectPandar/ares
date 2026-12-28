# Slicedata export failures keep recorded plate warnings

## Upstream boundary

`OrcaSlicer.cpp:7141-7180` moves the plate's warnings into
`sliced_info.warnings` after `Print::process()` returns; export-G-code and
slicedata work follow.  A failure in `Print::export_cached_data` at
`:7245-7255` therefore still reports the plate's warnings (and numeric
summary) with return code `-53`; the failing plate itself is not pushed into
`sliced_plates` because that push is at `:7275`.

## Ares boundary

`slice_plates.rs::on_complete` calls `slice_cache::export_plate` after warning
admission and records `publish_failure = Some(export_slicedata_failure(...))`.
The outer error handler unconditionally executes
`error.report.warnings.truncate(warning_prefix_len)`.  `warning_prefix_len` is
only set for the warning-rejection path; for an ordinary slicedata failure it
stays 0 and removes all warnings that core recorded for the plate.  Truncate
only when a warning-rejection failure consumed the warnings; for export/cache
failures pass the report unchanged into `with_plate_batch` so Native's
`warnings` array is preserved.

## Witness

`seam-gap-fill-group-key/seam20.3mf --slice 0 --skip-objects 1
--export-slicedata slicedata_dir` fails creating `slicedata_dir/1`; Native
reports `-53` with the floating-cantilever noncritical warning, while Ares
currently reports `warnings: []`.  An export-stage failure after a successful
slice keeps the warning as the neighbour; `--strict` rejects at the warning
stage and `--no-check` keeps the slicedata failure shape.
