# Global Settings in Slice Result Reports

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:6924-6932`: After the per-plate volume, triangle, and skip checks, sets `sliced_info.layer_height`, `sliced_info.wall_loops`, and `sliced_info.sparse_infill_density` from `m_print_config` (the global project config, before applying `part_plate->config()` to `new_print_config`).
- `OrcaSlicer/src/OrcaSlicer.cpp:557-559`: Writes those `sliced_info` fields to `result.json` on both success and failure after line 6926; failures before line 6926 (volume gate, skip/triangle checks) keep zero values.
- `OrcaSlicer/src/OrcaSlicer.cpp:4226`: `m_print_config.normalize_fdm()` adjusts the global project settings for project-level `spiral_mode` (wall loops 1, sparse infill 0), while a plate's own `spiral_mode` metadata applies only later and leaves the reported global values unchanged.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/plate_selection.rs`: Snapshot the global `normalize_fdm_1` report values before plate settings apply and retain them on the plate view.
- `crates/ares-core/src/project_slice/state/report.rs`: Keep a single `ReportConfig::from_project` source fed by the project report snapshot; remove `ReportConfig::from_views`, whose resolved views carry plate-only spiral normalization.
- `crates/ares-core/src/project_slice/state.rs:245-310`: Build the applied report config from `from_project` for both assembly and normal plates, not from resolved views.
- `crates/ares-core/src/project_slice/cli_plates.rs:311-365`: Capture the same three global values in the `after_volume_checks` callback (matching `cli_stl.rs:291-296`) and publish them on the plate progress report so a later empty/refused failure carries them through `CliPlateFailure.report` (`failure/report.rs:344-362`).

## Included Behavior

- Normal and later-refused prints report global `layer_height`, `wall_loops`, and `sparse_infill_density`: plate-only `spiral_mode` reports the project values (for example 2 and 15.0), project-level `spiral_mode` reports normalized 1 and 0, and both together report 1 and 0.
- An empty print failing after the volume/triangle checks (`nonprintable-inside` with `--arrange 0 --slice 1`) carries the global values; failures before those checks remain zero.

## Deferred Adjacent Behavior

- Report fields other than these three (warnings, sliced plate lists, upward/downward machine fields) and direct STL result reporting keep their existing channels.
