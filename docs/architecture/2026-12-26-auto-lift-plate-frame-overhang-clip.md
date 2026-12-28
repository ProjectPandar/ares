# `AutoLift::crosses_overhang` Plate-Frame Clipping (`GCode.cpp:10715-10776`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/GCode.cpp:10715-10776` (`GCode::needs_retraction::is_through_overhang`):
  - Keeps the candidate `travel` polyline in the plate coordinate system (non-negative bed coordinates).
  - For each print object instance, offsets the object's overhang bounding box by `scale_(EPSILON)` and translates it by `+instance_shift` into the plate frame, checking `instance_bbox.overlap(travel_bbox)` and `intersection_pl(travel, {instance_bbox.polygon()})`.
  - For each overhang `ExPolygon` in the recent layers, translates `overhang` by `+instance_shift` into the plate frame, checks `get_extents(overhang).overlap(travel_bbox)`, and tests `intersection_pl(travel, overhang)`.
- Clipping in the plate frame rather than subtracting `instance_shift` from `travel` matters when an intersection falls near a segment endpoint: translating into signed object-local coordinates can flip the coordinate sign, and Clipper2's truncating integer cast (`clipper.core.h:970-971`) rounds toward zero asymmetrically across zero, turning an empty grazing touch into a 1-unit intersection (selecting `SpiralLift` instead of `SlopeLift`).

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/motion/auto_lift/detect.rs`: record per-overhang `(BoundingBox, Range<usize>)` slices alongside the flattened `Layer::polygons` buffer (preserving `auto_lift/plugin.rs` observation unchanged).
- `crates/ares-core/src/project_slice/gcode_emit/motion/auto_lift.rs`: keep `travel` and `travel_bbox` in plate coordinates, translate `object_bounds` and each overlapping overhang's polygons by `+shift` before `intersection_open_polylines`.

## Included
- Plate-frame bounding-box translation (`+shift`) for `object_bounds`, per-layer quick reject, and per-overhang quick reject.
- Plate-frame translation (`+shift`) of each overlapping overhang's contour/hole polygons before `intersection_open_polylines`.

## Deferred
- Upstream's area-descending layer sort (`GCode.cpp:10755`), which is a pure short-circuit optimization for the boolean `any(...)` predicate and does not affect the return value.
