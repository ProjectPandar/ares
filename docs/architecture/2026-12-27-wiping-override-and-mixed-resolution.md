# Wiping Overrides With Layer Extruder Override and Mixed Resolution

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:122-178` (`LayerTools::wall_extruder_id`, `sparse_infill_filament_id`, `internal_solid_filament_id`, `extruder`): each selector uses the per-layer `extruder_override` when nonzero, converts the selected 1-based filament to a zero-based tool ID, and maps that tool through `resolve_mixed()` using the layer's `mixed_filament_resolution` map.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:448,484,781-900` (`collect_extruders`) and `ToolOrdering.hpp:63-75` (`is_overriddable_and_mark`): collection-time overridability runs after `extruder_override` is set but before `resolve_mixed_filaments()` populates `mixed_filament_resolution`, so `something_overridable` is decided with the unresolved virtual slot; the same check uses `LayerTools::extruder` for `filament_soluble`, which honors `extruder_override`.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:3394-3407` (`WipingExtrusions::is_overriddable`): assignment-time checks use the resolved `m_layer_tools->extruder(eec, region)` for `filament_soluble`.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:3495,3613-3614` (`mark_wiping_extrusions`, `ensure_perimeters_infills_order`): `is_extruder_order` and `has_extruder` consume `LayerTools::wall_extruder_id(region)` and `LayerTools::sparse_infill_filament_id(region)`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/wiping/source.rs`: construct per-region wall/sparse tools and per-collection tools from the active `LayerTools`, keeping both the unresolved slot (override applied, mixed mapping not yet applied) and the resolved tool.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/wiping.rs`: compute `something_overridable` with the unresolved slot while assignment-time `overridable` uses the resolved tool.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/collect.rs`: soluble checks for walls and fills use the override tool when present.
- Callers of `wiping::objects`: `wipe_tower/planning.rs`, `wipe_tower/type1/planning.rs`, and `tool_ordering/belt_purge.rs` pass the current `LayerTools`.

## Included

- Resolve `LayerTools::extruder_override` (already zero-based in Ares) and then the layer's `mixed_resolution` map for every region `wall_tool`/`sparse_tool` and every infill/perimeter collection `tool`.
- Preserve the unresolved slot on each collection for collection-time `something_overridable`, matching the pre-`resolve_mixed_filaments` timing in `collect_extruders`.
- Apply `extruder_override` to the `filament_soluble` checks in `collect::object` for both perimeter and fill categories.
- Preserve role-based filament selection when `extruder_override` is absent, and keep all metadata-based collection volume and role logic unchanged.

## Deferred

- Support-filament wipe overrides (`support_tools`) remain selected from object options, matching the upstream `flush_into_support` path.
- Mixed-sublayer emission ordering outside `WipingExtrusions` is unchanged.
