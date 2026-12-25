# Brim Support No-Brim Mask Extruder Gate (`Brim.cpp:635-665`, `Print.cpp:3789-3844`)

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Print.cpp:3789-3819`: `Print::_make_skirt()` builds `printExtruders` from `tool_ordering.tools_for_layer(layers_to_print.front().first).extruders` after `ToolOrdering::resolve_mixed_filaments()`, so `printExtruders` contains only resolved physical 0-based extruder IDs on the first layer (virtual mixed-filament slot IDs are not present).
- `OrcaSlicer/src/libslic3r/Print.cpp:3821-3844`: `objectExtruderMap` resolves mixed virtual slots for object brims, while `object->config().support_filament` remains raw.
- `OrcaSlicer/src/libslic3r/Brim.cpp:501-508,635-665`: `outer_inner_brim_area()` iterates `for (unsigned int extruderNo : printExtruders)` (converted to 1-based) and only adds `no_brim_area_support` for an object when `support_material_extruder == extruderNo`. When `support_filament == 0` and the object has support material, `support_material_extruder` falls back to `objectWithExtruder.second` (by-object) or `printExtruders.front() + 1` (by-layer). When `support_filament > 0` points to a virtual mixed slot (or any filament absent from `printExtruders`), `support_material_extruder == extruderNo` is never true and no support no-brim mask is added.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`: expose `Schedule::brim_print_extruders()` collecting first-layer resolved 0-based extruders from `tool_ordering` (by-layer) or `scoped_orderings` (by-object), mirroring `Print.cpp:3789-3819`.
- `crates/ares-core/src/project_slice/gcode_emit/orchestration.rs`: pass `schedule.brim_print_extruders()` to `BrimPlan::generate_all()`.
- `crates/ares-core/src/project_slice/gcode_emit/brim.rs`: gate `support_mask` on the `Brim.cpp:635-642` extruder match (`support_filament == 0 && !print_extruders.is_empty()` or `(support_filament - 1)` present in `print_extruders`).

## Included vs Deferred

- Included: matching `Brim.cpp:635-665` for normal and tree first-layer support no-brim masks when `support_filament` is default (`0`), a physical filament in `printExtruders`, or an unresolved virtual mixed slot / non-first-layer filament.
- Deferred: support-only no-brim masks on objects whose own `brim_type` is `NoBrim` (returned early before `support_mask` in `prepare_area`, unchanged).
