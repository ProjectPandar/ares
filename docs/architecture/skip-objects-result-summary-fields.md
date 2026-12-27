# Prior Plate Summary Fields on `CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP`

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:6927-6932` (`CLI::run` per-plate slicing loop):
  - Populates `sliced_info.layer_height`, `sliced_info.wall_loops`, and `sliced_info.sparse_infill_density` on the first plate that reaches `apply`.
- `OrcaSlicer/src/OrcaSlicer.cpp:6670-6673` (`CLI::run` skip-objects plate check):
  - When a subsequent plate in `--slice 0` skips every printable object, passes the already-populated `sliced_info` to `record_exit_reson(outfile_dir, CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP, index + 1, ..., sliced_info)` (`return_code = -60`, exit status `196`).
  - When `--slice N` directly targets a plate with all objects skipped, no prior plate ran, so `sliced_info` remains zeroed (`0.0`, `0`, `0.0`).

## Ares Destination Boundary

- `crates/ares-cli/src/failure/report.rs` (`CliFailure::with_plate_batch`):
  - Include `-60` (`CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP`) in the `return_code` whitelist that copies non-zero `layer_height`, `wall_loops`, and `sparse_infill_density` from `report` onto `family` (which `cli_plates::prepare_plates` already populates with the last completed plate's `SlicedPlate`).

## Included and Deferred Behavior

- **Included**: Retaining prior plate `layer_height`, `wall_loops`, and `sparse_infill_density` in `result.json` when a later plate under `--slice 0` fails with `-60` (`CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP`), while keeping `--slice N` single-plate `-60` summary fields at zero.
- **Deferred**: Other `result.json` return codes already handled by `with_plate_batch` are unchanged.
