# Logical `is_extruder_used` mask for by-object and IMEX prints

## Upstream boundary

Port `OrcaSlicer/src/libslic3r/GCode.cpp`:

- `:3614-3645`: for `PrintSequence::ByObject`, iterate the object instances in sequential print order and construct `ToolOrdering` for each object with the running initial extruder. The last object's `tool_ordering` is the ordering left in scope for the rest of `_do_export`.
- `:3833-3835`: seed the `is_extruder_used` logical-slot array from `tool_ordering.all_extruders()`.
- `:3838-3878`: for an `is_imex` printer with a non-empty object list and a valid `initial_extruder_id`, resolve the active mode with `get_imex_active_tools` (`:3386-3410`), skip the primary physical carriage, and mark each active secondary carriage's resolved logical filament slot via `imex_secondary_logical_slots` (`IMEXHelpers.cpp:539-555`) and `resolve_filament_for_head` (`IMEXHelpers.cpp:557-576`). A head-to-filament override is used when it names a valid physical-map slot; otherwise `first_filament_for_physical_head` (`IMEXHelpers.cpp:213-223`) supplies the first matching physical-map entry.
- `:3881`: publish the resulting bool array as the `is_extruder_used` placeholder.

`tool_ordering.all_extruders()` is logical-filament indexed. The primary IMEX carriage is intentionally not added by the secondary loop because it is already represented by the object-assigned filaments in the primary ordering.

## Ares destination boundary

`crates/ares-core/src/project_slice/gcode_emit/machine/first_filaments/used_mask.rs` owns the mask, `machine/first_filaments.rs` resolves and stores it, and `machine/first_filaments/export.rs` publishes it. Replace the by-object `Ok(None)` escape with:

1. the last by-object instance's `OrderingScope::ObjectPrescan` ordering for every by-object print, including IMEX, belt, wipe-tower, and dynamic-ordering projects; and
2. the upstream IMEX secondary-slot additions for `is_imex` projects.

The mask stays logical-slot indexed and publishes logical secondary slots, not physical indices. `InitialFilaments` always owns the published mask; the independent `base_config` fallback is removed because every export placeholder configuration receives the mask from `InitialFilaments::insert` or `refresh_writer_state`.

## Included and deferred

Included: by-object static and dynamic ordering masks, IMEX primary and secondary logical slots, mode-roster lookup, plate `imex_head_filament_map` overrides, physical-map fallback, duplicate suppression, the `max(64, filament_diameter.len())` array bound, and removal of the redundant `base_config` fallback.

Deferred: other IMEX pressure-advance, temperature, and parallel-motion consumers; wipe-tower and belt ordering semantics outside the used mask.
