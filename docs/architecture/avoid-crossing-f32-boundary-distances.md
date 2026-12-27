# `AvoidCrossingPerimeters` `f32` Cumulative Boundary Distances

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `AvoidCrossingPerimeters` rewrite slice, not an Ares-owned routing policy.

- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.hpp` stores `AvoidCrossingPerimeters::Boundary::boundaries_params` as `std::vector<std::vector<float>>` and `Intersection::distance` as `float`.
- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:870-876` (`precompute_polygon_distances`) accumulates cumulative edge lengths in `float`: each edge norm is computed via `(p[i] - p[i - 1]).cast<double>().norm()`, narrowed to `float`, and summed in `float`.
- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:206-209` (`extend_for_closest_lines`) and `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:607-610` (`avoid_perimeters_inner`) compute `dist_from_line_begin = (point - poly[line_idx]).cast<float>().norm()` in `float` and add it in `float` to `boundaries_params[border_idx][line_idx]`.
- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:413-443` (`get_shortest_direction`) compares `total_length_forward < total_length_backward` in `float`.

Exact Rust destination:
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/boundary.rs:23,133,255-274` (`contour_lengths: Vec<Vec<f32>>`, `cumulative_distances`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/router.rs:26,212-218,243-247` (`Intersection::distance: f32`, `distance_f32`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/router/closest_lines.rs:118-121,164-172` (`distance_of` in `f32`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/router/path_shape.rs:15-17` (consume `f32` lengths and distances directly).

## Defect and scope

Ares previously stored `contour_lengths` as `Vec<Vec<f64>>` and accumulated both cumulative contour lengths and `Intersection::distance` in `f64`, narrowing to `f32` only inside `shortest_direction_is_forward`. On symmetric contours (such as `Voron_Design_Cube_v7.drc` with `enable_support = 1` and `reduce_crossing_wall = 1`), the 1-ULP difference between `f32` and `f64` cumulative rounding flipped `forward < backward`, choosing the opposite detour around the symmetric contour.

- **Included:** Store `contour_lengths` as `Vec<Vec<f32>>` with `f32` accumulation of `(dx*dx + dy*dy).sqrt() as f32` matching `precompute_polygon_distances`, and compute `Intersection::distance` in `f32` using `(dx as f32, dy as f32)` norm matching `avoid_perimeters_inner` and `extend_for_closest_lines`.
- **Deferred / out of scope:** `get_closest_lines_in_radius`, `simplify_travel`, and `inner_offset` remain unchanged.
