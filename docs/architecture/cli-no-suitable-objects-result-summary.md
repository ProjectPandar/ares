# Populating `result.json` print summary fields on post-apply `CLI_NO_SUITABLE_OBJECTS`

When a CLI `--slice` run rejects a plate with `CLI_NO_SUITABLE_OBJECTS` (`-50`, exit `206`),
`result.json` carries either zeroes (`0.0`, `0`, `0.0`) or the project's global
`layer_height`, `wall_loops`, and `sparse_infill_density` depending on which gate rejected the
plate.

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f7`). Paths are relative to `src/`.

- `OrcaSlicer.cpp:6560-6574`: `model.update_print_volume_state(build_volume)` checks whether any
  instance is inside the print volume before `Print::apply`. If `count == 0` (e.g. an empty plate
  or an object outside the build volume), `record_exit_reson` writes `CLI_NO_SUITABLE_OBJECTS`
  while `sliced_info.{layer_height, wall_loops, sparse_infill_density}` are still zero.
- `OrcaSlicer.cpp:6925-6932`: after volume and triangle checks pass, `CLI::run` populates
  `sliced_info.layer_height`, `sliced_info.wall_loops`, and `sliced_info.sparse_infill_density`
  from `m_print_config`.
- `OrcaSlicer.cpp:7047-7055`: after `Print::apply` and `Print::validate`, `if (print->empty())`
  rejects plates whose in-volume instances are all non-printable (`printable="0"`) with
  `CLI_NO_SUITABLE_OBJECTS`, serializing the already-populated `sliced_info` fields into
  `result.json` (`OrcaSlicer.cpp:557-559`).

## Ares destination boundary

- `--slice 0` (`crates/ares-core/src/project_slice/cli_plates.rs`): populate a `SlicedPlate` with
  `layer_height`, `wall_loops`, and `sparse_infill_density` inside `prepare_plates`'s
  `after_volume_checks` callback (matching `cli_stl.rs:283-292`), feeding `CliPlateFailure.report`
  which `crates/ares-cli/src/failure/report.rs:356-364` copies into `result.json` for `-50`.
- `--slice N` (`crates/ares-core/src/project_slice/state/validation.rs`, `state/entry.rs`,
  `profile_entry.rs`, `load_stages.rs`, and `crates/ares-cli/src/failure/slicing.rs`): thread
  `Option<&mut SlicedPlate>` into `prepare_loaded_project_slice_with_validation`'s
  `after_volume_checks` callback and attach plate metadata via `with_plate_metadata` on
  `SliceError::NoSuitableObjects` in `selected_failure` (`failure/report/plate_metadata.rs:12`
  already covers `-50`).

## Included and deferred behavior

- **Included**: Recording `m_print_config` `layer_height` (`f32`), `wall_loops`, and
  `sparse_infill_density` (`f32`) right after volume and triangle checks (`OrcaSlicer.cpp:6925-6932`)
  across both `--slice 0` and `--slice N`, while preserving zero values when pre-apply volume or
  empty-plate checks fail earlier (`OrcaSlicer.cpp:6560-6574`).
- **Deferred**: No changes to `crates/ares-cli/src/failure/report.rs` or `state.rs`.

## Verification

- Dual-lane (`official` and `seeded`) CLI parity tests covering:
  - A 2-plate `.3mf` whose Plate 1 contains an in-volume `printable="0"` instance on both
    `--slice 0` and `--slice 1` (`exit 206`, populated `layer_height`, `wall_loops`,
    `sparse_infill_density` in `result.json` matching Native).
  - Non-regression controls on an empty plate and an out-of-bounds plate (`exit 206`,
    zero `layer_height`, `wall_loops`, `sparse_infill_density` in `result.json` matching Native).
