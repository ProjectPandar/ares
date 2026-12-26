# Spec: Exclusion-volume trimming of normal supports and rafts

Upstream boundary:
- `OrcaSlicer/src/libslic3r/Support/SupportMaterial.cpp:556-558` — `PrintObjectSupportMaterial::generate` calls `trim_support_layers_by_exclusion_volumes` after `generate_raft_base` and before `generate_support_layers`.
- `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:61-183` — `object_layer_id_at_z`, `support_layer_uses_interface_material`, `support_exclusion_filaments`, `support_exclusion_areas_for_layers`, and `trim_support_layers_by_exclusion_volumes`.
- `OrcaSlicer/src/libslic3r/ExclusionVolumeGeometry.cpp:58-69,99-184` — `bed_exclusion_z_ranges_overlap`, `active_bed_exclusion_footprints`, `bed_exclusion_physical_extruders`, and `active_bed_exclusion_footprints_for_object`.

## Cause

`crates/ares-core/src/project_slice/support_material/grid_generation.rs` calls `generate_raft_base` and immediately proceeds to `generate_support_layers` without trimming support or raft layers against configured bed collision volumes. Likewise, the raft-only path in `crates/ares-core/src/project_slice/raft/bridge/project.rs` (`raft_schedule.rs` and `slicedata/capture.rs`) builds `RaftLayerPlan` polygons without trimming them against bed collision volumes. As a result, normal (`grid`/`snug`) supports and rafts extrude directly through active `bed_exclude_volumes` / `extruder_bed_exclude_volumes` collision regions.

## Destination

- New module: `crates/ares-core/src/project_slice/support_material/exclusion_volumes.rs`
- Normal support + raft call site: `crates/ares-core/src/project_slice/support_material/grid_generation.rs` and minimal context construction in `crates/ares-core/src/project_slice/support_material/project.rs`
- Raft-only call sites: `crates/ares-core/src/project_slice/gcode_emit/layers/raft_schedule.rs` and `crates/ares-core/src/project_slice/slicedata/capture.rs`
- Parity tests: `crates/ares-cli/tests/orca_parity/support_exclusion_volumes.rs` (registered in `crates/ares-cli/tests/orca_parity/case_support/extra.rs`)

## Included

- Guard trimming on `has_bed_exclude_volumes` (`SupportCommon.cpp:116`) so legacy 2D `bed_exclude_area` output remains untouched.
- Filter `get_bed_excluded_regions_by_extruder_at` to `BedExcludeRegion::is_collision_volume()` (`SupportCommon.cpp:119-127`).
- Partition support/raft layers by `support_layer_uses_interface_material` (`RaftInterface`, `BottomContact`, `BottomInterface`, `TopContact`, `TopInterface` vs `RaftBase`, `Base`, `BaseInterface`) and resolve filaments via `support_exclusion_filaments` (`SupportCommon.cpp:71-102`).
- Compute per-layer `[bottom_print_z(), print_z]` (`[print_z - height, print_z]`) exclusion polygons in object-local coordinates by translating each instance by `-instance.shift_without_plate_offset()`, unioning, expanding by `SCALED_EPSILON`, and subtracting with `ApplySafetyOffset::Yes` (`difference_polygons_paths_with_safety_offset`) from `polygons`, `contact_polygons`, `overhang_polygons`, and `enforcer_polygons` (`SupportCommon.cpp:81-85,130-183`; `ExclusionVolumeGeometry.cpp:168-184`).
- Apply the same trimming to raft-only `RaftLayerPlan` layers and skip raft layers that become empty after trimming.

## Deferred

- Tree and organic support exclusion-volume trimming (`TreeSupport.cpp`).
- Per-layer Bambu automatic nozzle-group routing (`get_layered_nozzle_group_result`) on multi-extruder printers; unresolved automatic mappings conservatively union all physical extruders matching `ExclusionVolumeGeometry.cpp:160-165`.

## Exit criteria

- RED test commit fails against both `official` and `seeded` Native 2.5.0 before the fix commit (with legacy 2D `bed_exclude_area` control passing).
- GREEN fix commit passes all new tests and normal-support/raft/exclusion-volume neighbour tests in both `official` and `seeded` lanes.
- `cargo fmt --all -- --check`, all 4 Tier-1 `cargo clippy -- -D warnings` targets, `hk` pre-push hooks, `<= 400` LOC per `.rs` file, and zero new lint suppressions.
