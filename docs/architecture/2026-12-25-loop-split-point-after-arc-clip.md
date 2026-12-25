# Loop split at the nearest point: the point the split hands back

## OrcaSlicer boundary

- `src/libslic3r/GCode.cpp:8545-8549`, `GCode::extrude_loop`: a loop that
  is not a perimeter is split at the point nearest to the nozzle,
  `loop.split_at(last_pos, false)`. A closed gap-fill loop takes this way.
- `src/libslic3r/ExtrusionEntity.cpp:274-328`, `ExtrusionLoop::split_at`:
  the nearest point `p` is snapped to an end of its segment (`:281-296`),
  the path is split with `path.polyline.split_at(p, &p1, &p2)` (`:303`),
  the parts replace the path (`:305-324`), and the loop is rotated with
  `split_at_vertex(p)` (`:327`).
- `src/libslic3r/Polyline.cpp:852-893`, `Polyline3::split_at(Point &point,
  ...)`: `point` is a reference. When it is a vertex of the polyline
  (`:857-862`), the polyline is split with `split_at_index` and `point`
  becomes the last point of the first part, or the first point of the
  second part when the first part is not valid.
- `Polyline.cpp:766-796`, `Polyline3::split_at_index`, with
  `split_fitting_result_before_index` (`:948-979`): when the vertex lies
  inside a fitted arc, the arc is cut there and the last point of the
  first part is replaced by the end point of the cut arc, which is not
  the vertex.
- `ExtrusionEntity.cpp:195-241`, `split_at_vertex`: searches the point
  with `find_point(point, scaled_epsilon)` (`MultiPoint.cpp:620-635`), so
  it finds the moved end point only when it is given the moved point.

## Rust boundary

`seam_placement/split.rs`, `split_at_projected`: the parts were built as
upstream, but the rotation searched the snapped projection. With an arc
cut at that vertex the end point lies some micrometres away, the search
found nothing and the loop kept its first point: it started at the first
point of its first path, not at the point nearest to the nozzle. The
rotation now searches the last point of the first part, or the first
point of the second part when there is no first part.

A loop of one path is not affected: its two parts are joined in the new
order before the search, in both programs.

## Included and deferred

Included: the point given to the rotation, for both callers of
`split_at_projected` (the seam of a perimeter loop that is not on a
vertex, and loops split at the nozzle position).
Deferred: nothing of `ExtrusionLoop::split_at`.

Verification: `sweep_parity/large_models/gap_fill_loop_start.rs` compares
the complete output for a tube of 512 triangles whose hole sits 0.05 mm
off the centre, on the Elegoo Neptune 4 with its stock presets. The gap
between the walls is filled with one closed loop of several paths with
fitted arcs.
