# Head-wrap detect zone with instance bounding boxes

OrcaSlicer v2.5.0 (`40ecc66f7`) evaluates `in_head_wrap_detect_zone` against
the union of each instance's model bounding-box projection and the print's
first-layer convex hull, not only against sliced first-layer polygons.

## OrcaSlicer producer

- `src/libslic3r/GCode.cpp:3936-3951` visits every print object and every
  instance on it. For each instance, `PrintInstance::get_bounding_box`
  (`Print.cpp:7124-7126`) returns `ModelObject::instance_bounding_box`
  with its full transformation (`Model.cpp:1782-1793`), merging the
  transformed bounds of every model-part volume through the instance and
  volume matrices. The XY extents are converted to the scaled lattice with
  `coord_t(scale_(bbox.min.x()))` and the equivalent maximum coordinates, then
  emitted as the four corners of an axis-aligned projection rectangle.
- `src/libslic3r/GCode.cpp:3953-3959` appends
  `print.first_layer_convex_hull()` to those instance projections, unions the
  polygons, intersects that union with the configured
  `head_wrap_detect_zone` polygon, and publishes `true` when the intersection
  is non-empty. On a tilted belt printer the first physical layer can have no
  polygons while the instance bounding box still intersects the detect zone,
  so omitting the instance rectangles reports `false` where Native reports
  `true`.
- The detect zone polygon is built by scaling each configured point and adding
  the scaled plate offset (`GCode.cpp:3955-3957`). The existing projection
  check's use of the first-layer hull is retained; this slice adds the missing
  per-instance projection rectangles.

## Rust destination

- `crates/ares-core/src/project_slice/gcode_emit/placeholders/bounds.rs::insert_head_wrap_detect_zone`
  keeps the existing per-object first-layer hull intersection check and also
  loops over each traversal print object's selected instances through
  `traversal.print_object_config(index)` and its `instance_indices`. For each
  instance it calls `footprint::instance_model_bounds`, converts the returned
  `min` and `max` XY coordinates with `CoordinateScale::checked_scale` (the
  truncating scaled-lattice conversion matching `coord_t(scale_(...))`), and
  creates the four-corner rectangle polygon.
- A rectangle counts as a zone hit when its intersection with the detect zone
  polygon is non-empty. Testing each projection independently is equivalent to
  intersecting the union with the zone: the union's intersection with the zone
  is non-empty exactly when some input projection intersects it. The result is
  stored as `in_head_wrap_detect_zone` as before.

## Included behaviour

- A stock MK4 project with a bed-covering detect zone and a start template that
  renders `in_head_wrap_detect_zone` publishes and renders `true` on a tilted
  belt printer (`--belt-printer=1`), matching Native even when the first-layer
  hull alone does not intersect the zone.
- The same project sliced without belt mode (`--belt-printer=0`) remains `true`
  and matches Native as a control.
- Empty or fewer-than-three-point detect zones still evaluate to `false`; hits
  from the existing first-layer hull checks keep their results.

## Deferred behaviour

- The upstream plate-offset translation of the detect zone polygon
  (`GCode.cpp:3957`) is unchanged from the existing implementation; this slice
  only adds per-instance bounding-box projections.
- The source of the existing per-object first-layer hull projection, first-layer
  print bounds and center, adaptive bed mesh, `max_print_z`, and progress/wall
  ordering are unchanged.

## Failure modes

- Keeping only the sliced first-layer hull projection skips instances whose
  first layer is empty or outside the zone and reports `false` on a belt lead-in
  layer.
- Using a model-space bounding box with translation removed places the
  projection at the origin instead of the instance placement.
- Iterating all source-model instances instead of the selected print object's
  `instance_indices` includes instances outside the selected print object.
- Using a point or rounded coordinates instead of the scaled min/max corners
  changes boundary intersection results.
- Treating a degenerate or short detect zone as a hit emits `true` where Native
  emits `false`.

## Verification

- Take the stock MK4 project, set `head_wrap_detect_zone` to the bed-covering
  polygon `0x0,250x0,250x210,0x210`, and replace `machine_start_gcode` with a
  template that renders `in_head_wrap_detect_zone`. Slice with the CLI
  `--belt-printer=1` override; compare the executable block from
  `; EXECUTABLE_BLOCK_START` through the first `;LAYER_CHANGE` line against
  Native and confirm Native renders `; HEADWRAP true`.
- Repeat with `--belt-printer=0` on the same project as the control; compare the
  same start region and confirm Native renders `; HEADWRAP true`.
- Exclude the rest of the file because of deferred progress and wall ordering
  differences. Run both cases in the official and seeded reference modes.
