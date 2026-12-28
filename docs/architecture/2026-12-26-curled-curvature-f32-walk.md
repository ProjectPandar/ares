# Curled-Perimeter Curvature Window Walk Precision

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/ExtrusionProcessor.hpp:374-431` (`estimate_points_properties<..., true>`):
  - Stores per-segment lengths in `std::vector<float> distances_for_curvature`, narrowing each `(b.position - a.position).norm()` (`double` Euclidean length) to `float`.
  - Accumulates `float accumulated_distance` across all segments and skips curvature evaluation unless `accumulated_distance > EPSILON` (`1e-4`).
  - For each window in `{3.0f, 9.0f, 16.0f}`, walks backward and forward accumulating `float dist_backwards` / `float dist_forwards` in `float`, comparing `dist + line_dist > window_size * 0.5` (where `dist + line_dist` sums in `float` before promotion to `double`), interpolating the cut point in `double` with Eigen's `normalized()`, and computing `float new_curvature = angle(...) / window_size` (dividing `double` `atan2` by `double(window_size)` before narrowing to `float`).

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/overhang/curl/geometry.rs` (`curvatures_for_needed`, `walk`):
  - Store `predecessor_length` as `Vec<f32>` using `((dx * dx + dy * dy).sqrt()) as f32` and accumulate `accumulated_distance: f32`.
  - Return early when `f64::from(accumulated_distance) <= 1e-4`.
  - Accumulate `distance: f32` inside `walk`, comparing `f64::from(distance + line_dist) > half_window` and using `f64::from(distance)` in the `f64` remainder and `(delta.0 * delta.0 + delta.1 * delta.1).sqrt()` in the unit direction.
  - Divide `cross.atan2(dot) / f64::from(window)` in `f64` before casting to `f32`.

## Included

- Exact `f32` segment-length table, `accumulated_distance > EPSILON` guard, `f32` backward/forward walk distance accumulation, and `f64`-then-`f32` curvature division in `curvatures_for_needed` and `walk`.

## Deferred

- Sub-sampling / segment splitting ahead of curvature estimation (`ExtrusionProcessor.hpp:340-368`), already handled in `curl/mod.rs`.
