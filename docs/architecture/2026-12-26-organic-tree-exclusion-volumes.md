# Spec: Bed exclusion volumes for organic tree supports

## Upstream boundary

- `OrcaSlicer/src/libslic3r/Support/TreeSupport3D.cpp:3488-3522` — builds `tree_layer_z_ranges` over `config.raft_layers` followed by `print_object.layers()`, queries `support_exclusion_areas_for_layers(print_object, tree_layer_z_ranges, false)`, unions each layer with `support_exclusion_areas_for_layers(print_object, tree_layer_z_ranges, true)` whenever `tree_uses_interface_material` (`!config.raft_layers.empty() || support_interface_top_layers > 0 || number_of_support_interface_bottom_layers > 0`), and passes `exclusion_areas` to `TreeModelVolumes`.
- `OrcaSlicer/src/libslic3r/Support/TreeModelVolumes.cpp:76,197-209` — after shifting support blockers by `config.raft_layers.size()`, resizes `m_anti_overhang` to `std::max(m_anti_overhang.size(), additional_excluded_areas.size())`, appends `additional_excluded_areas[layer_idx]`, and unions each layer so branch collision, avoidance, and placeable-area generation route around 3D bed collision volumes.
- `OrcaSlicer/src/libslic3r/Support/TreeSupport3D.cpp:3670` — calls `trim_support_layers_by_exclusion_volumes` after `generate_raft_base` (covering both normal organic tree runs and the raft-only `generate_raft_contact` branch at `:3663`) and before `generate_support_layers`.
- `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:104-183` — `support_exclusion_areas_for_layers` and `trim_support_layers_by_exclusion_volumes` (gated on `has_bed_exclude_volumes` so legacy 2D `bed_exclude_area` output is preserved).
- `OrcaSlicer/src/libslic3r/Print.cpp:3581,3716` — `PrintObject::generate_support_material` executes before `Print::set_nozzle_group_result`, so unresolved automatic multi-nozzle Bambu mappings conservatively union all physical extruders' exclusion volumes during support planning and trimming.

## Cause

`crates/ares-core/src/project_slice/support_material/tree/organic/generation.rs` constructs `TreeModelVolumes` without `additional_excluded_areas` and invokes `generate_support_layers` right after `generate_raft_base` without trimming support or raft layers against `SupportExclusionContext`. As a result, organic tree branches, interfaces, and rafts ignore configured `bed_exclude_volumes` and `extruder_bed_exclude_volumes` under `shared`, `per_extruder`, and `toolhead_offset` modes.

## Destination

- `crates/ares-core/src/project_slice/support_material/exclusion_volumes.rs` — expose `exclusion_areas_for_ranges` reusing `SupportExclusionContext` for arbitrary `(z_min, z_max)` ranges.
- `crates/ares-core/src/project_slice/support_material/project.rs` — construct `SupportExclusionContext` once per object and pass it to both `TreeInput` and `GridSupportInput`.
- `crates/ares-core/src/project_slice/support_material/tree/organic/generation.rs` — compute `tree_layer_z_ranges` and the `tree_uses_interface_material` union mask for `TreeModelVolumes`, and trim generated organic support/raft geometry right after `generate_raft_base`.
- `crates/ares-core/src/project_slice/support_material/tree/model_volumes.rs` — accept `additional_excluded_areas` in `TreeModelVolumes::new` and merge/union each layer into `anti_overhang` after raft-shifting blockers.
- `crates/ares-cli/tests/orca_parity/organic_tree_exclusion_volumes.rs` (registered in `crates/ares-cli/tests/orca_parity/case_support/extra.rs`) — dual-lane parity coverage.

## Included

- Shared, `per_extruder`, and `toolhead_offset` 3D collision volumes on organic tree supports, including raft layers, raft-only zero-overhang objects, multi-instance objects, and dual-nozzle Bambu Lab printers (`Print.cpp:3581,3716`).
- Interface-material union gating (`!config.raft_layers.empty() || support_interface_top_layers > 0 || bottom_interface_layers > 0`), including leaving base-only trees unaffected when only an unused interface extruder has a collision volume.
- Opt-in guard via `has_bed_exclude_volumes` (`SupportCommon.cpp:116`) so legacy 2D `bed_exclude_area` output stays unchanged.

## Deferred

- Non-organic tree styles (`tree_slim`, `tree_strong`, `tree_hybrid` in `TreeSupport.cpp:1901-1955`), which upstream does not pass through `support_exclusion_areas_for_layers` or `trim_support_layers_by_exclusion_volumes`.
- Belt-printer exclusion volume projection interactions.
