# ARD-0138: slicing warnings in failed-slice result reports

## Upstream boundary

All citations are OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:7066-7285`: one `try` block wraps `print->process()`,
  the post-process conflict check, the slicing-warning drain at
  `:7142-7178`, `print_fff->export_gcode()` at `:7190`, statistics, slicedata
  export and the slicing-time limit. Both process and export exceptions reach
  the same `record_exit_reson(..., sliced_info)` catch.
- `src/OrcaSlicer.cpp:7142-7178`: non-critical `g_slicing_warnings` collected
  by the status callback are written into `sliced_info.warnings`
  (`cli_record_warning`) only after `print->process()` returns and the
  post-process conflict check passes. Exceptions thrown inside `process()`
  therefore reach the catch with `sliced_info.warnings` empty; exceptions
  thrown during or after `export_gcode()` reach it with the drained warnings.
- `src/OrcaSlicer.cpp:7134-7140`: the post-process conflict refusal also exits
  before the warning drain.
- `src/libslic3r/Print.cpp:3617-3618,5640` and
  `src/libslic3r/GCode.cpp:2386-2401,2453`: prime-tower footprint refusal and
  empty-first-layer refusal are process-time failures; warnings emitted by
  object slicing earlier in the same process call are not in the report.

## Decision

`SlicedPlate.warnings` are kept in `result.json` only when the failure occurs
after the warning-collection block (`OrcaSlicer.cpp:7142-7178`). The rule is
selected by an exhaustive `SliceError` classification in
`crates/ares-cli/src/failure/slicing.rs` and applied by both failure paths
(`selected_failure` and `plate_failure`):

- Kept: `Slicing { export_started: true, .. }`, `CustomGCode`,
  `ToolpathOutsidePrintableArea`, `NonFiniteFeedrate`, and plugin failures
  whose step runs in GCode export/post-processing (`SimplifyPath`,
  `GCodePostProcess`).
- Not kept: pre-process and validation errors, `GcodePathConflict`,
  `Slicing { export_started: false, .. }`, `WipeTowerOutsidePrintableArea`,
  `EmptyFirstLayers`, `FilamentHeadGrouping`, `FlowSpacing`,
  `BedExcludeCoversBed`, and plugin failures in slicing/process steps.
- `SlicingWarningsRejected` continues through `check_direct`, which records
  the non-critical warnings up to the rejecting critical warning.

This keeps the export-phase custom-gcode and warning-rejection reports intact
while matching Native on process-phase errors such as a prime tower outside
the printable area.
