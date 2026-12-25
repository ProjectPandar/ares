# CLI Saved Single-Plate Sliced Export Error Reports

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:2820-2842,3005`: populates `sliced_info.upward_machines` from the saved or refreshed machine preset before project config validation.
- `OrcaSlicer/src/OrcaSlicer.cpp:4282-4283`: writes `result.json` with `CLI_INVALID_VALUES_IN_3MF` (`-18`) carrying the populated `sliced_info` (including `upward_compatible_machine` at `OrcaSlicer.cpp:549-551`).
- `OrcaSlicer/src/OrcaSlicer.cpp:4892,7134-7193`: populates `sliced_info.downward_machines` and writes the single-plate slice failure report when slicing stops inside the plate pass.

## Ares Destination Boundary

- `crates/ares-cli/src/export_3mf/saved.rs` and `crates/ares-cli/src/export_3mf/saved/plates.rs`:
  - `plates::single_plate_error` must only consume `upward_report` and `downward_report` (`std::mem::take`) when it handles the error and returns `Err(CliFailure)`.
  - When `plates::single_plate_error` passes an unhandled error (such as `SliceError::InvalidValuesInProject`) back as `Ok(error)` to `errors::map_export_error`, `upward_report` and `downward_report` remain intact so `result.json` emits `upward_compatible_machine` (and `downward_compatible_machine` when populated) matching Native.

## Included and Deferred Behavior

- **Included**: Preserving `upward_report` and `downward_report` across `plates::single_plate_error` fallback returns on the saved single-plate sliced 3MF export path.
- **Deferred**: None.
