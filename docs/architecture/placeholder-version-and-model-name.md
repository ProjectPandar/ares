# Placeholder `{version}` and `model_name` Scope Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:112-118` (`PlaceholderParser::PlaceholderParser` unconditionally binds `"version"` to `SoftFever_VERSION`)
- `OrcaSlicer/src/libslic3r/GCode.cpp:4041` (`this->placeholder_parser().set("model_name", new ConfigOptionString(print.get_model_name()))`)
- `OrcaSlicer/src/libslic3r/Print.cpp:5683-5691` (`Print::get_model_name()` returns `model().model_info->model_name`, empty string when absent)

Upstream `PlaceholderParser` always exposes `{version}` in every G-code template hook (`machine_start_gcode`, `machine_end_gcode`, layer/filament hooks, and `filename_format`), and binds `model_name` from `Print::get_model_name()` (the 3MF `Title` metadata) rather than `first_object_name`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/placeholders.rs`
  - Bind `"version"` to `crate::ORCA_SLICER_COMPATIBILITY_VERSION` in `base_config` (`PlaceholderParser.cpp:114`).
  - Bind `"model_name"` from `traversal.project.documents().model_metadata.get("Title")` (defaulting to `""`) rather than copying `first_object_name` (`GCode.cpp:4041`, `Print.cpp:5683-5691`).
- `crates/ares-core/src/project_slice/gcode_emit/filename.rs`
  - Remove the now-redundant `"model_name"` and `"version"` insertions already provided by `placeholders::base_config`.
- `crates/ares-cli/tests/orca_parity/runner/placeholder_object_metadata.rs`
  - Verify `{version}` and `{model_name}` parity against Native 2.5.0 in `machine_start_gcode` and `machine_end_gcode`.

## Included and Deferred Behavior

- **Included:** Deterministic `{version}` (`"2.5.0"`) and `model_name` (`Title` metadata / empty string) across all G-code hooks and `filename_format`.
- **Deferred:** Wall-clock and environment placeholders (`timestamp`, `year`..`second`, `user`, `SLIC3R_*`) remain governed by deterministic export metadata.

## Existing Scaffolding

`placeholders.rs:base_config` previously omitted `"version"` (inserting it only inside `filename.rs`) and initialized `"model_name"` by cloning `"first_object_name"`. This change aligns `base_config` directly with `PlaceholderParser.cpp:114` and `GCode.cpp:4041`.
