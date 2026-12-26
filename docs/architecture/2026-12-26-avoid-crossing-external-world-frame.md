# External Avoid-Crossing Detour Routing in World Coordinates

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:1159-1214`: `get_boundary_external` collects holes across all objects and instances at the layer `print_z`, translates each instance's holes by `instance.shift` into the world/plate coordinate frame, reverses CW holes to CCW, expands them by `get_perimeter_spacing_external(layer) / 2.f`, and reverses contours back so normals point outward.
- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:1255-1335`: when `use_external` is active, `AvoidCrossingPerimeters::travel_to` computes `scaled_origin = Point::new_scale(gcodegen.origin()(0), gcodegen.origin()(1))` (`Point.hpp:214`), translates `start = gcodegen.last_pos() + scaled_origin` and `end = point + scaled_origin` into world coordinates, initializes and queries `m_external` in world coordinates, runs `avoid_perimeters(m_external, start, end, ...)`, checks `max_travel_detour_distance`, and finally translates the resulting polyline back to object-local coordinates via `result_pl.translate(-scaled_origin)` (`:1327-1328`).
- `OrcaSlicer/src/libslic3r/Line.hpp:70, 147`: `line_alg::distance_to_squared` and `line_alg::intersection` convert `double` coordinates back to `coord_t` via C++ truncation toward zero. Because truncation toward zero is asymmetric across zero (rounding down for positive world coordinates vs. rounding up for negative object-local coordinates), shifting external holes into object-local coordinates instead of shifting `[start, end]` into world coordinates produces 1-scaled-unit waypoint differences whenever an external detour intersects a hole contour in a negative object-local quadrant.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/boundary.rs`:
  - Remove the `translate` shift from `Boundary::build_external` so external hole contours stay in the plate/world coordinate frame matching `get_boundary_external`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing.rs`:
  - Replace `frame_shift` with `scaled_origin` in `ExternalPathInput` and `route_origin_external`.
  - In `external_path`, shift `[start, end]` by `+scaled_origin` into world coordinates before checking/building the cached external boundary and running `route_scaled`, then translate every routed point back by `-scaled_origin` matching `result_pl.translate(-scaled_origin)`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs`:
  - Pass `origin_scaled` directly to `route_origin_external` in `route_origin`.

## Included and Deferred Behavior

- **Included**: World-frame external `AvoidCrossingPerimeters` boundary construction, cache containment checks, `avoid_perimeters` routing, detour-cap evaluation, and `-scaled_origin` back-translation for both layer-travel (`avoid_crossing::route`) and origin-travel (`motion::origin::route_origin`) paths.
- **Deferred**: Internal (`!use_external`) `AvoidCrossingPerimeters` routing remains in the active object's local coordinate frame (`scaled_origin = Point(0, 0)`), matching `AvoidCrossingPerimeters.cpp:1258-1260`. The compile-time disabled `#ifdef INCLUDE_SUPPORTS_IN_BOUNDARY` branches (`AvoidCrossingPerimeters.cpp:1165, 1182, 1196, 1210`) remain omitted.
