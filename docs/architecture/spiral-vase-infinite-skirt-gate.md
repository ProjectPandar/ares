# Spiral vase infinite-skirt gate

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `Print::has_infinite_skirt()` (`OrcaSlicer/src/libslic3r/Print.cpp:833-842`) returns `false`
  when `belt_printer` is enabled, and otherwise `draft_shield == dsEnabled && skirt_loops > 0`.
- `GCode::process_layer` (`OrcaSlicer/src/libslic3r/GCode.cpp:6658-6672`) gates
  `result.spiral_vase_enable` on `!print.has_infinite_skirt()`. When `draft_shield` is `enabled`
  but `skirt_loops == 0`, no infinite draft shield is printed and spiral vase mode stays enabled
  on body layers (emitting the spiral Z ramp and final flat top pass).

## Port

| Upstream | Ares |
| --- | --- |
| `Print::has_infinite_skirt()` (`Print.cpp:833-842`) | `project_slice::gcode_emit::spiral_vase::SpiralVaseFilter::from_traversal` (`infinite_skirt` field) |
| `GCode::process_layer` spiral enable (`GCode.cpp:6659`) | `project_slice::gcode_emit::spiral_vase::SpiralVaseFilter::is_body_layer` |

Included: matching `Print::has_infinite_skirt()`'s `!belt_printer && draft_shield == Enabled && skirt_loops > 0` predicate inside `SpiralVaseFilter::from_traversal`.
Deferred: `GCode::change_layer` spiral Z travel (`GCode.cpp:8474-8479`), handled separately.
