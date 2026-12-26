# ArcFitter scaled-integer circle and arc fitting parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Circle.cpp:18–198` (`Circle::try_create_circle`, `Circle::get_polar_radians`, `Circle::is_over_deviation`, `Circle::get_closest_perpendicular_point`, `Circle::get_deviation_sum_squared`):
  - Operates directly on integer `coord_t` scaled `Point`s with `SCALED_EPSILON` (`1e-4 / SCALING_FACTOR`, `libslic3r.h:109`) for the determinant gate (`:36`), `sqrt(dx * dx + dy * dy)` in scaled units (`:52, 128, 136, 177, 190`), `Point(center_x, center_y)` (`std::round`, `Point.hpp:208`) at `:56`, integer-truncated perpendicular closest point `out[0] = x1 + t * (x2 - x1)` (`:161–162`), and inclusive `ZERO_TOLERANCE = 5e-6` endpoint gate (`Circle.hpp:12, 42–57`).
- `src/libslic3r/Circle.cpp:280–492, 576–593` (`ArcSegment::try_create_arc`, `are_points_within_slice`, `ray_intersects_segment`):
  - Rejects arcs with `std::fabs(angle_radians) < EPSILON` (`:367`), computes polar angles from scaled integer deltas via `atan2(dy, dx)` plus `2 * PI` when negative (`:110–113`), and tests `std::fabs(dot) < SCALED_EPSILON` (`:583`) in scaled units.
- `src/libslic3r/ArcFitter.cpp:15–101` (`ArcFitter::do_arc_fitting`):
  - Passes `Polyline(current_segment).length()` and `scaled<double>(resolution)` (`LayerRegion.cpp:1106`) in scaled units directly to `ArcSegment::try_create_arc`.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/arc.rs`
- `crates/ares-core/src/project_slice/gcode_emit/motion/arc/circle.rs`
- `crates/ares-core/src/project_slice/gcode_emit/motion/arc/simplify.rs`
  - Convert input points once to scaled `[i64; 2]` in `simplify_points`, run `fit_ranges_into`, `try_arc`, `fit_circle`, `is_over_deviation`, `deviation_sum_squared`, `polar`, `ray_intersects_segment`, and `Polyline::length` directly in scaled integer/double units matching `Circle.cpp` and `ArcFitter.cpp`, and unscale only the resulting fitted arc `center`, `radius`, and `length` on output.
  - Replace the ad-hoc `a.abs() < 1.0` determinant gate with `SCALED_EPSILON`, add the missing `angle.abs() < 1.0e-4` gate, use `(dx * dx + dy * dy).sqrt()` instead of mm-domain `.hypot()`, and remove the mm-domain annulus precheck and unscale/rescale round-trips.

## Included and deferred behavior

- Included: scaled-integer parity for `Circle::try_create_circle`, `is_over_deviation`, `get_closest_perpendicular_point`, `get_deviation_sum_squared`, `ArcSegment::try_create_arc`, `are_points_within_slice`, `ray_intersects_segment`, and `ArcFitter::do_arc_fitting`.
- Deferred: no changes to Douglas-Peucker simplification (`douglas_peucker_into`, which already runs on scaled `[i64; 2]`) or to `retained.rs` arc clipping.

## Verification

Add a CLI parity test in `crates/ares-cli/tests/orca_parity/sweep_parity/archimedean_arc_fitting.rs` slicing `tests/parity/pragostroj-tree-hole-propagation/feature-plate.stl` with `top_surface_pattern`, `bottom_surface_pattern`, and `internal_solid_infill_pattern` set to `archimedeanchords`, `solid_infill_direction = 30`, and `enable_arc_fitting = 1`. Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.
