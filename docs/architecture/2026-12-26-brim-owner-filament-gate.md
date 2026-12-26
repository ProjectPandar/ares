# Per-Extruder Bed-Exclude Brim Owner-Filament Gate

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:14328-14345`: `has_bed_exclude_volumes` and `active_bed_exclude_volume_mode` test whether collision volumes are configured for the active `BedExcludeVolumeMode`.
- `OrcaSlicer/src/libslic3r/Print.cpp:3242-3263, 3822-3842, 3860-3862`: `getObjectExtruderMap` resolves each object's 1-based first-layer owner filament from `object_first_layer_wall_extruders.front()` (`ToolOrdering.cpp:851-868, 947-948`) or, when empty (such as when every first-layer perimeter is overridden by `flush_into_objects`), the minimum `outer_wall_filament_id` across first-layer regions with extrusions; `Print.cpp:3822-3842` resolves virtual mixed slots through first-layer `mixed_filament_resolution`; `m_brimFilamentMap` stores the 0-based `filament - 1`.
- `OrcaSlicer/src/libslic3r/Brim.cpp:490-526`: `make_brim` iterates `printExtruders` and generates an object's brim and object-island / no-brim masks only when `objectWithExtruder.second == extruderNo`.
- `OrcaSlicer/src/libslic3r/Print.cpp:4326-4386`: each `SkirtBrimGroup::Brim` carries the owner `filament_id` from `m_brimFilamentMap` (for combined clusters, the first instance's filament).
- `OrcaSlicer/src/libslic3r/GCode.cpp:6060-6082` (`GCode::generate_object_brim`): sets `wait_for_owner_filament = has_bed_exclude_volumes(m_config) && active_bed_exclude_volume_mode(m_config) != BedExcludeVolumeMode::Shared` and returns early before checking or erasing `m_objsWithBrim` when `wait_for_owner_filament && brim_filament_id != extruder_id`.

## Rust Destination Boundary

- `crates/ares-core/src/options/bed_exclusion.rs`: expose `pub(crate) fn collision_volumes_configured` to evaluate `has_bed_exclude_volumes`.
- `crates/ares-core/src/project_slice/extrusion_islands/tool_regions.rs`: add `RegionToolUsage::has_extrusions`.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs` & `orchestration.rs`: expose `Schedule::brim_mixed_resolution` and pass `&Schedule` into `BrimPlan::generate_all`.
- `crates/ares-core/src/project_slice/gcode_emit/brim/bed_area.rs` & `brim.rs`: resolve each object's own 0-based `owner_filament` (`Print.cpp:3242-3263, 3822-3842`) and gate object brim generation on `print_extruders.contains(&owner_filament)` (`Brim.cpp:490, 526`).
- `crates/ares-core/src/project_slice/gcode_emit/brim/types.rs`, `owner.rs`, `combined.rs`: record `filament_id: usize` on `BrimPlan`.
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`, `tool_entry.rs`, `brim_emit.rs`: pass the active 0-based `extruder_id` into `brim_emit::emit` and skip emission (without marking instances emitted) when `wait_for_owner_filament && plan.filament_id != extruder_id`.

## Included

- Per-object `m_brimFilamentMap` resolution matching `Print.cpp:3242-3263, 3822-3842, 3860-3862`, including fallback when `flush_into_objects` empties first-layer non-overridable wall extruders and mixed-slot resolution.
- `Brim.cpp:490, 526` `printExtruders` membership gate on object brim generation.
- `wait_for_owner_filament` gating for both grouped and ungrouped planar brims in `PerExtruder` and `ToolheadOffset` modes when collision volumes are configured.
- Retaining existing first-visit emission order in `Shared` mode or when no collision volumes are configured.

## Deferred

- `compatible_brim_nozzles` physical-nozzle split for `combine_brims = true` across different physical nozzles (`Print.cpp:4318-4328`).
