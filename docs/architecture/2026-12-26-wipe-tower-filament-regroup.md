# Re-Run Filament Grouping After `insert_wipe_tower_extruder`

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:445-476` (`ToolOrdering::sort_and_build_data`): runs `reorder_extruders_for_minimum_flush_volume`, then `fill_wipe_tower_partitions`, and when `insert_wipe_tower_extruder()` inserts the dedicated `wipe_tower_filament` into any layer, runs a second pass of `reorder_extruders_for_minimum_flush_volume` followed by `enforce_mixed_component_order` and `fill_wipe_tower_partitions`.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:2858-3095`: inside `reorder_extruders_for_minimum_flush_volume`, every pass recomputes `used_filaments` from the current `layer_filaments`, runs filament-head/nozzle grouping (static or dynamic), writes back `filament_map` / `filament_volume_map` / `filament_nozzle_map` to config, refreshes `m_nozzle_group_result`, checks post-group printability, and reorders layer tools against the updated map.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/recommend/group_pass.rs`: extract the single-pass grouping, map write-back, config-block refresh, and printability check from `recommend.rs` so it can run both before and after `partitions::insert_extruder`.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/recommend.rs` (`build_recommended`): run Pass 1 (`group_pass::run` -> reorder / dynamic sequences -> `partitions::fill`), and whenever `partitions::insert_extruder` mutates `layers`, re-run Pass 2 (`group_pass::run` on the updated layers -> reorder / dynamic sequences -> `partitions::fill`), publishing the final `nozzle_groups`, `layered_group`, `process_nozzle_assignments`, `grouped_filaments`, and refreshed `config_block`.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering.rs`: split `finish_layers` into reorder/partition helpers + `finalize_ordering` so `build_recommended` drives the two-pass sequence directly while scoped/non-recommended callers keep the existing path.

## Included

- Second-pass filament grouping, map write-back (`filament_map`, `filament_volume_map`, `filament_nozzle_map`), config-block refresh, `nozzle_groups` / `layered_group` / `process_nozzle_assignments` / `grouped_filaments` publication, and post-group printability validation whenever `insert_wipe_tower_extruder` adds `wipe_tower_filament` to layer tools.
- Handling `AutoForFlush`, `AutoForMatch`, `Manual`, `NozzleManual`, and dynamic filament-selector modes identically to Pass 1.
- Leaving prints where `insert_wipe_tower_extruder` returns `false` byte-identical.

## Deferred

- Scoped `ByObject` `ToolOrdering::sort_and_build_data(PrintObject, ...)` second-pass grouping (upstream skips grouping write-back inside the per-object overload when `objects.size() > 1`, `ToolOrdering.cpp:3048`).
