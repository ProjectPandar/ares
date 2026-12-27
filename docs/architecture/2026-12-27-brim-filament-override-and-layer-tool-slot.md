# Brim Filament Override and Layer Tool-Slot Resolution Parity

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:122-178,865-867`: `LayerTools::extruder` resolves a 1-based region filament with `extruder_override` first, converts it to a 0-based slot, then applies `resolve_mixed`; `collect_extruders` records `firstLayerExtruders` with the same `extruder_override`.
- `OrcaSlicer/src/libslic3r/Print.cpp:3242-3263,3822-3862`: `getObjectExtruderMap` carries the first-layer override filament into `m_brimFilamentMap`, then resolves mixed filament slots before brim matching.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.hpp:195-200`: `LayerTools::resolve_mixed` is the single slot-to-component mapping.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering.rs`: add one `LayerTools` method for resolving a filament selector (override first, then mixed component).
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/wiping/source.rs`, `layers/tool_buckets/object.rs`, `brim/bed_area.rs`: all use that method instead of duplicating override/mixed lookup.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`: expose first-layer `LayerTools` for brim owner resolution instead of only the mixed-resolution map.

## Included

- Resolve the first-layer `LayerTools::extruder_override` and `mixed_resolution` when selecting the object's brim owner filament, including a whole-object filament change from the first layer.
- Keep resolving the unresolved slot separately where collection-time wiping overridability needs it.
- Preserve existing behavior for later-layer changes, `flush_into_objects`, per-object skirts, and support/raft combinations.

## Deferred

- Brim geometry and support/raft masking logic are unchanged.
- Mixed-sublayer splitting and wiping override semantics remain as implemented in the prior wiping slice.
