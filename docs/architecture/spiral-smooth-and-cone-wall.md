# Smooth spiral vase and cone wipe tower scaling

Two targeted parity slices ported from OrcaSlicer v2.5.0 (`40ecc66f78`) across smooth spiral vase post-processing and cone wipe tower brim polygon construction.

## Included

| Upstream | Behavior | Ares |
| --- | --- | --- |
| `src/libslic3r/GCode/SpiralVase.cpp:19,134,139,156,187-195` | `SpiralVaseHelpers::distance` promotes `float` axis deltas to `double` via `pow(..., 2)` before summing and taking `sqrt`, then narrows to `float`. `SpiralVase::process_layer` computes an unclamped `float` `factor = len / total_layer_length`, compares `dist` and `modified_dist_XY` in `float`, tracks `last_point` in `float`, and scales `E` as `float(line.e() * modified_dist_XY / dist_XY)`. | `crates/ares-core/src/gcode_spiral_vase.rs`, `geometry.rs`, `project.rs`, `project/smoothing.rs` |
| `src/libslic3r/GCode/WipeTower2.cpp:2730-2732` | `WipeTower2::generate_support_cone_wall` scales each `Vec2f` boundary vertex with `Point::new_scale(pt)` (double-precision `scale_`) rather than `f32` division, keeping offset cone infill and brim coordinates aligned with Native. | `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/geometry/cone.rs` |

## Deferred

- `WipeTower2::finish_layer` (`WipeTower2.cpp:2096`) `SHAPE_REVERSED` box shift remains unreachable upstream (`WipeTower2.hpp:129-130` always keeps `SHAPE_NORMAL`).

## Verification

Each slice is covered by a Native-backed CLI parity test under `crates/ares-cli/tests/orca_parity/sweep_parity/` run in both official and seeded comparison lanes, comparing complete G-code output against OrcaSlicer v2.5.0.
