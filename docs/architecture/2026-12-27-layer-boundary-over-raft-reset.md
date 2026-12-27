# Layer-Boundary Reset of `m_object_layer_over_raft` Before Skirt Emission

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:6732-6736`: At the start of `GCode::process_layer`, immediately after `change_layer(print_z)` and before emitting skirt, draft shield, brim, or wipe tower, upstream resets `m_object_layer_over_raft = false`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:7625-7630, 7675, 7706, 7859-7864`: `m_object_layer_over_raft` is set to `true` only when entering an object instance whose `object_layer->id() == slicing_parameters().raft_layers()` (with `id() > 0`), and temporarily cleared to `false` during support emission.
- `OrcaSlicer/src/libslic3r/GCode.cpp:9598-9605, 9632-9636`: `GCode::extrude_path` overrides extrusion speed to `initial_layer_infill_speed` whenever `path_on_first_layer || object_layer_over_raft()` unless `skirt_speed > 0.0` overrides it for `erSkirt`. Because `m_object_layer_over_raft` is `false` during skirt emission on layers above a raft, skirt and draft-shield paths with `skirt_speed == 0` use their normal non-first-layer speed (`support_speed`), not `initial_layer_infill_speed`.

## Rust Boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`, `crates/ares-core/src/project_slice/gcode_emit/layers/boundary.rs`, and `crates/ares-core/src/project_slice/gcode_emit/layers/boundary/advance.rs`: Remove the premature layer-level `object_layer_over_raft` parameter computed from `entries[0]` before skirt emission, and reset `state.object_layer_over_raft = false` inside `advance_for_layer`.
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry.rs:341-357`: `apply_object_layer` continues to set `state.object_layer_over_raft` per object entry when entering object extrusion (`GCode.cpp:7630, 7864`).

## Included

- Multi-layer skirts (`skirt_height > raft_layers`) and draft shields (`draft_shield = enabled`) on the first object layer above a raft with `skirt_speed = 0`, plus non-regression control with explicit `skirt_speed > 0`.

## Deferred

- Per-object `first_layer_acceleration_over_raft` behavior on non-skirt paths is already governed by `apply_object_layer` and unchanged.
