# Belt Brim Live Layer State for Retraction Checks

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:6735,7556-7563,7608-7629,10821` (`GCode::process_layer`, `GCode::emit_belt_brim_bands`, `GCode::generate_object_brim`, `GCode::needs_retraction`):
  - `process_layer()` installs the chunk's representative layer `m_layer = &layer` (`layers[0].layer()`) at `:6735`.
  - Ordinary-layer apron bands (`emit_belt_brim_bands` at `:7561`) and coincident object belt brims (`generate_object_brim` at `:7616`) both run *before* `m_layer = layer_to_print.layer()` (`:7629`).
  - Inside both functions, `m_config` and `m_belt_floor_object` (`BeltFloorObjectGuard`, `:6045,6270`) are bound to the brim's own `PrintObject`, while `m_layer` remains the live layer (representative `layers[0]` before the first visit, or the previous visit's layer thereafter; `nullptr` only inside `process_belt_brim_layer` at `:6197`).
  - During brim travels, `needs_retraction` (`:10821`) evaluates `m_retract_when_crossing_perimeters.travel_inside_internal_regions(*m_layer, travel)` against that live `m_layer`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`: track the live `active_layer: Option<[usize; 2]>` initialized from `entries[0]` at the start of each ordinary layer chunk and updated after each `tool_entry::emit` visit.
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry.rs`: pass `active_layer` into `belt_brim::emit_coincident` while keeping the brim object's config and `BeltBands` bound to `object_index`.
- `crates/ares-core/src/project_slice/gcode_emit/layers/belt_brim.rs`: evaluate `LayerGeometry` (`internal_surfaces` and `avoid_crossing` slices) from the live `active_layer` for ordinary-layer apron bands and coincident belt brims, while keeping pure-apron layers (`process_belt_brim_layer`) at `None` / `belt_apron = true`.

## Included and Deferred Upstream Behavior

- **Included**: matching `GCode.cpp`'s live `m_layer` lifetime across `emit_belt_brim_bands` (`:7561`) and `generate_object_brim` (`:7616`) on ordinary multi-object belt layers, so `reduce_infill_retraction` checks in `should_skip_retraction` match upstream `needs_retraction` (`:10821`).
- **Deferred**: orphan end-of-layer belt-brim sweep (`GCode.cpp:8148-8160`, `belt_brim.rs::sweep`) is left unchanged here to avoid overlap with concurrent multi-copy belt-brim work.

## Compatibility Shell Status

Previously `belt_brim::emit_coincident` always built `LayerGeometry` from the destination object's own layer, and ordinary-layer `emit_aprons` always passed empty `internal_surfaces`. Threading the live `active_layer` directly mirrors upstream's `m_layer` update order at `GCode.cpp:6735,7629`.
