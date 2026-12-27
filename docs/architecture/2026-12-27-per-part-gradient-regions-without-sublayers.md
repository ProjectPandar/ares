# Per-Part Gradient Regions Without Mixed Sublayers

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/PrintApply.cpp:2060-2079` (`Print::apply`): builds `slot_per_part_enabled` from `filament_is_mixed`, two `filament_mixed_components`, `filament_mixed_gradient`, and `filament_mixed_gradient_per_part` only; `enable_mixed_color_sublayer` is not consulted.
- `OrcaSlicer/src/libslic3r/PrintApply.cpp:1054-1154` (`generate_print_object_regions`): uses `slot_per_part_enabled` to count per-slot model-part users and tags qualifying model-part regions with `gradient_volume_id`, producing distinct `PrintRegion`s per part even when sublayer splitting is disabled.

## Rust Destination Boundary

- `crates/ares-core/src/project/region_graph/gradient.rs`: remove `supports_per_part` and keep `enabled_slots` as the sole per-part region gate.
- `crates/ares-core/src/project/effective_config/candidates.rs`: always compute `gradient_slots` from `gradient::enabled_slots`.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed.rs`: drop the `supports_per_part` gate on the per-part gradient curve path.

## Included

- Per-part gradient regions and `gradient_volume_id` tagging are enabled whenever `filament_mixed_gradient_per_part` is active for a two-component gradient slot, independent of `enable_mixed_color_sublayer`.
- `enable_mixed_color_sublayer` continues to gate sublayer splitting and mixed-sublayer emission in `MixedFilaments`.

## Deferred

- Mixed-sublayer splitting behavior for `enable_mixed_color_sublayer=1` is unchanged.
- Region-order behavior in `parts-type2-tower.3mf` will be verified after removing the gate and adjusted separately if the region list still diverges.
