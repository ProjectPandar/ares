# CLI slicing failures before warning recording drop the plate warnings

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless listed.

## Upstream boundary

- `OrcaSlicer.cpp:7007-7045` runs `print->validate(&warnings)`. A
  validation error writes stderr and exits before the plate's validation
  warnings reach the CLI callback or `sliced_info.warnings`.
- `OrcaSlicer.cpp:7141-7180` records `g_slicing_warnings` as
  `slicing_warning_non_critical` (or strict failures) only after
  `print->process` returns, immediately before `export_gcode` at `:7188`.
- `Print.cpp:5628-5635` (`_make_wipe_tower` / `validate_printable_bottom`)
  throws `SlicingError("Prime tower is partially outside the printable
  area, and it cannot be printed.")` during `print->process`. The throw
  exits through the slicing-error handler before `:7141` records the
  non-critical warnings already emitted by the plate.
- Therefore result.json on that exit has `warnings: []`, even when the
  process emitted `It seems object ... has a floating cantilever.` before
  the tower footprint check failed.

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/geometry/bottom.rs`
  (`validate_printable_bottom` raises `SliceError::WipeTowerOutsidePrintableArea`)
- `crates/ares-core/src/project_slice.rs` (stores process warnings into the
  plate report before the gcode emit step that raises the error)
- `crates/ares-cli/src/failure/plate.rs` (`plate_failure` clears report
  warnings for exits before warning recording)
- `crates/ares-cli/src/failure/slicing.rs` (`selected_failure` keeps report
  warnings unless the error is an early exit)

## Included behaviour

- `SliceError::WipeTowerOutsidePrintableArea` clears the plate report's
  warnings in both the batched plate failure path and the direct-project
  failure path, so exit 156 result.json writes `warnings: []`.
- stdout, stderr, `error_string` (`Failed slicing the model...`), and
  result.json fields stay unchanged for the refusal.

## Deferred

- No change to when successful slices record validation or process
  warnings; successful runs still emit `slicing_warning_non_critical`.
- No change to the estimated-tower validation or the exact generated
  footprint check itself.

## Failure modes

- Keeping the warnings collected before the tower footprint error makes
  result.json list `slicing_warning_non_critical` on the exit 156 refusal,
  while the original records no warning because the process error aborts
  before its warning-recording block.
